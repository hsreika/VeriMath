"""Compare text-only and EOS-aware veRL rewards on the same sampled arithmetic answers."""
import argparse
import asyncio
from collections import Counter
from fractions import Fraction
from hashlib import file_digest
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
from time import perf_counter

import numpy as np
import torch
from transformers import AutoModelForCausalLM, AutoTokenizer
from verl import DataProto
from verl.trainer.ppo.core_algos import get_adv_estimator_fn, get_policy_loss_fn
from verl.workers.config.actor import ActorConfig
from verl.workers.config.optimizer import FSDPOptimizerConfig, build_optimizer

from verl_cpu_smoke import eos_manager, grade, manager

QUESTIONS = [("3 + 2 = ?", "5"), ("7 - 6 = ?", "1"), ("2 + 9 = ?", "11"), ("12 / 3 = ?", "4")]
GROUP = 6


def prompts(tokenizer):
    examples = [{"role": "system", "content": "Return only the integer answer."},
                {"role": "user", "content": "2 + 2 = ?"}, {"role": "assistant", "content": "4"},
                {"role": "user", "content": "9 - 6 = ?"}, {"role": "assistant", "content": "3"}]
    texts = [tokenizer.apply_chat_template([*examples, {"role": "user", "content": question}],
                                           tokenize=False, add_generation_prompt=True)
             for question, _ in QUESTIONS]
    return tokenizer([text for text in texts for _ in range(GROUP)], padding=True, return_tensors="pt")


def policy_step(model, weight, inputs, responses, mask, scores, decided, groups):
    # Compute the group baseline and the loss on the same set of graded samples.
    counts = Counter(groups[i] for i, keep in enumerate(decided) if keep)
    indices = [i for i, keep in enumerate(decided) if keep and counts[groups[i]] >= 2]
    if not indices:
        return {"graded_in_groups": 0, "nonzero_advantages": 0, "max_weight_change": 0.0}
    kept = groups[indices]
    valid = mask[indices]
    advantages, _ = get_adv_estimator_fn("grpo")(scores[indices], valid, kept, norm_adv_by_std_in_grpo=False)
    values = scores[indices].sum(-1)
    means = {g: values[kept == g].mean().item() for g in set(kept)}
    expected = values.new_tensor([value.item() - means[g] for value, g in zip(values, kept, strict=True)])
    torch.testing.assert_close(advantages, expected[:, None] * valid)
    active = int(expected.count_nonzero())
    if not active:
        return {"graded_in_groups": len(indices), "nonzero_advantages": 0, "max_weight_change": 0.0}

    device = weight.device
    targets = responses[indices].to(device)
    ids = torch.cat((inputs.input_ids[indices], targets), dim=1)
    attention = torch.cat((inputs.attention_mask[indices], valid.to(device)), dim=1)
    before = weight.detach().clone()
    optimizer = build_optimizer([weight], FSDPOptimizerConfig(lr=1e-5, weight_decay=0))
    optimizer.zero_grad()
    logits = model(ids, attention_mask=attention, position_ids=(attention.cumsum(1)-1).clamp_min(0)).logits
    logits = logits[:, inputs.input_ids.size(1)-1:-1]
    logp = logits.log_softmax(-1).gather(-1, targets.unsqueeze(-1)).squeeze(-1)
    config = ActorConfig(strategy="fsdp", rollout_n=GROUP, ppo_micro_batch_size_per_gpu=len(indices))
    loss, _ = get_policy_loss_fn(config.policy_loss.loss_mode)(
        logp.detach(), logp, advantages.to(device), valid.to(device), config=config)
    loss.backward()
    assert torch.isfinite(weight.grad).all() and weight.grad.norm() > 0
    optimizer.step()
    delta = (weight.detach() - before).abs().max().item()
    assert delta > 0 and torch.isfinite(weight).all()
    # Each policy starts from the weights that actually generated these samples.
    with torch.no_grad():
        weight.copy_(before)
    return {"graded_in_groups": len(indices), "nonzero_advantages": active, "max_weight_change": delta}


async def trial(model, tokenizer, inputs, weight, graders, seed, limit):
    torch.manual_seed(seed)
    cuda = weight.is_cuda
    if cuda:
        torch.cuda.synchronize()
        torch.cuda.reset_peak_memory_stats()
    start = perf_counter()
    with torch.no_grad():
        output = model.generate(**inputs, do_sample=True, top_k=0, top_p=1.0, temperature=1.0,
                                max_new_tokens=limit, pad_token_id=tokenizer.pad_token_id)
    responses = output[:, inputs.input_ids.size(1):].cpu()
    generation_s = perf_counter() - start
    eos = responses.eq(tokenizer.eos_token_id).long()
    mask = (eos.cumsum(-1)-eos == 0)
    groups = np.repeat(np.arange(len(QUESTIONS)), GROUP)
    keys = [QUESTIONS[g][1] for g in groups]
    proto = DataProto.from_dict(
        tensors={"prompts": inputs.input_ids.cpu(), "responses": responses,
                 "attention_mask": torch.cat((inputs.attention_mask.cpu(), mask), -1)},
        non_tensors={"data_source": ["math"] * len(keys), "reward_model": [{"ground_truth": k} for k in keys]})
    samples = []
    for i, (tokens, valid) in enumerate(zip(responses, mask, strict=True)):
        ids = tokens[valid].tolist()
        samples.append(dict(question=int(groups[i]), ids=ids, text=tokenizer.decode(ids, skip_special_tokens=True),
                            ended=ids[-1] == tokenizer.eos_token_id))

    policies = {}
    for label, grader in graders.items():
        start = perf_counter()
        scores, details = await grade(grader, proto)
        grading_s = perf_counter() - start
        rewards = scores.sum(-1).tolist()
        decided = []
        for i, (sample, detail, score) in enumerate(zip(samples, details, rewards, strict=True)):
            status = detail["verimath_status"]
            assert score == {"equivalent": 1, "not_equivalent": 0}.get(status, 0.25)
            assert detail["verimath_decided"] == (score != 0.25)
            assert scores[i, len(sample["ids"])-1] == score
            decided.append(detail["verimath_decided"])
            sample[label] = status
            if label == "require_eos":
                assert detail["verimath_ended"] == sample["ended"]
                assert status == (sample["text_only"] if sample["ended"] else "inconclusive")
            if (label == "text_only" or sample["ended"]) and re.fullmatch(r"[+-]?[0-9]+", sample["text"].strip()):
                assert score == float(Fraction(sample["text"].strip()) == int(keys[i]))
        start = perf_counter()
        step = policy_step(model, weight, inputs, responses, mask, scores, decided, groups)
        if cuda:
            torch.cuda.synchronize()
        policies[label] = dict(**step, grading_s=grading_s, update_s=perf_counter()-start,
                               statuses=dict(Counter(s[label] for s in samples)))
    return dict(seed=seed, max_new_tokens=limit, generation_s=generation_s, policies=policies, samples=samples,
                peak_cuda_bytes=torch.cuda.max_memory_allocated() if cuda else None)


async def main(args):
    torch.set_num_threads(4)
    tokenizer = AutoTokenizer.from_pretrained(args.model_dir, local_files_only=True, padding_side="left")
    model = AutoModelForCausalLM.from_pretrained(args.model_dir, local_files_only=True, dtype=torch.float32,
                                                 use_kernels=False).eval().to(args.device)
    model.requires_grad_(False)
    weight = model.model.layers[-1].self_attn.q_proj.weight
    weight.requires_grad_(True)
    inputs = prompts(tokenizer).to(args.device)
    options = ["+reward.custom_reward_function.reward_kwargs.extraction=strict",
               "+reward.custom_reward_function.reward_kwargs.ungraded_score=0.25"]
    graders = {"text_only": manager(tokenizer, *options), "require_eos": eos_manager(tokenizer, *options)}
    runs = []
    for seed in args.seeds:
        short, long = [await trial(model, tokenizer, inputs, weight, graders, seed, limit) for limit in (1, 8)]
        for a, b in zip(short["samples"], long["samples"], strict=True):
            assert a["ids"] == b["ids"][:1]
            if a["text_only"] != b["text_only"]:
                key = QUESTIONS[a["question"]][1]
                print(f"Key {key}: prefix {a['text']!r} ({a['text_only']}), "
                      f"longer reply {b['text']!r} ({b['text_only']})", flush=True)
        runs.extend((short, long))
        for run in (short, long):
            print(f"Seed {seed}, {run['max_new_tokens']} tokens, generation {run['generation_s']:.3f} s", flush=True)
            for policy, data in run["policies"].items():
                print(f"  {policy}: {data['statuses']}, {data['nonzero_advantages']} nonzero advantages, "
                      f"max weight change {data['max_weight_change']:.8f}", flush=True)
    if args.output:
        with (args.model_dir / "model.safetensors").open("rb") as stream:
            weights = file_digest(stream, "sha256").hexdigest()
        report = dict(weights_sha256=weights, device=args.device, gpu=torch.cuda.get_device_name() if weight.is_cuda else None,
                      packages={n: version(n) for n in ("verimath", "verl", "torch", "transformers", "tensordict")},
                      python=platform.python_version(), platform=platform.platform(), questions=QUESTIONS, runs=runs)
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model-dir", type=Path, required=True)
    parser.add_argument("--device", choices=("cpu", "cuda"), default="cpu")
    parser.add_argument("--seeds", type=int, nargs="+", default=[43, 44, 45])
    parser.add_argument("--output", type=Path)
    asyncio.run(main(parser.parse_args()))
