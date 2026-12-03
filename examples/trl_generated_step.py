"""Take a GRPO step on replies sampled from a local SmolLM2-135M-Instruct snapshot."""

import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import torch
from datasets import Dataset
from transformers import AutoModelForCausalLM, AutoTokenizer
from transformers.trainer_callback import PrinterCallback
from trl import GRPOConfig, GRPOTrainer

from trl_numeric_choices import make_numeric_choice_reward
from verimath.trl import make_reward


MODEL = "HuggingFaceTB/SmolLM2-135M-Instruct"
REVISION = "12fd25f77366fa6b3b4b768ec3050bf629380bac"
FILES = ["config.json", "generation_config.json", "model.safetensors", "special_tokens_map.json",
         "tokenizer.json", "tokenizer_config.json"]

QUESTIONS = [
    ("What is 3 times 4?", ["12", "7", "9", "16"], "A"),
    ("Which fraction equals one half?", ["1/4", "2/4", "3/4", "4/4"], "B"),
    ("What is 15 minus 6?", ["6", "8", "9", "21"], "C"),
    ("How many minutes are in two hours?", ["30", "60", "90", "120"], "D"),
]


def dataset(tokenizer, questions, choices):
    rows = []
    for question, values, key in questions:
        options = "\n".join(f"{label}. {value}" for label, value in zip(choices, values, strict=True))
        messages = [
            {"role": "system", "content": "Answer the multiple-choice math question with just one letter."},
            {"role": "user", "content": f"{question}\n{options}\nReply with {', '.join(choices[:-1])} or {choices[-1]} only."},
        ]
        prompt = tokenizer.apply_chat_template(messages, tokenize=False, add_generation_prompt=True)
        rows.append(dict(prompt=prompt, ground_truth=key, option_values=values))
    return Dataset.from_list(rows)


def run(model_dir, seed, device="cpu", *, questions=QUESTIONS, choices="ABCD", score_by="label"):
    torch.set_num_threads(4)
    torch.manual_seed(seed)
    cuda = device == "cuda"
    if cuda and not torch.cuda.is_available():
        raise RuntimeError("--device cuda requires a CUDA-capable GPU and a CUDA build of PyTorch")
    tokenizer = AutoTokenizer.from_pretrained(model_dir, local_files_only=True)
    # The offline snapshot contains the weights and tokenizer. Use PyTorch's
    # built-in operators during generation and training on either device.
    model = AutoModelForCausalLM.from_pretrained(model_dir, dtype=torch.float32, local_files_only=True,
                                                 use_kernels=False)
    model.to(device)
    model.requires_grad_(False)
    last_layer = model.model.layers[-1]
    last_layer.requires_grad_(True)
    weight = last_layer.self_attn.q_proj.weight
    before = weight.detach().clone()

    grade = make_numeric_choice_reward(tokenizer.eos_token_id, choices=choices, score_by=score_by)
    data = dataset(tokenizer, questions, choices)
    prompt_index = {row["prompt"]: i for i, row in enumerate(data)}
    if not data or len(prompt_index) != len(data):
        raise ValueError("the one-step batch needs one or more distinct prompts")
    prompt_tokens = {tuple(tokenizer(prompt).input_ids): i for prompt, i in prompt_index.items()}
    if len(prompt_tokens) != len(data):
        raise ValueError("two prompts have identical token IDs")
    batch_size = 6 * len(data)
    records = []
    scoring_ns = 0
    observed = Counter()

    def reward(prompts, completions, completion_ids, ground_truth, option_values, **kwargs):
        nonlocal scoring_ns
        start = perf_counter_ns()
        scores = grade(completions, completion_ids, ground_truth, option_values)
        scoring_ns += perf_counter_ns() - start
        for prompt, reply, ids, score in zip(prompts, completions, completion_ids, scores, strict=True):
            records.append(dict(question=prompt_index[prompt], reply=reply, ids=list(ids),
                                ended=bool(ids and ids[-1] == tokenizer.eos_token_id), score=score))
        return scores

    class CheckedTrainer(GRPOTrainer):
        def compute_loss(self, model, inputs, **kwargs):
            # The trainer shuffles samples. Keep token IDs and multiplicity to
            # check the advantage actually entering the loss for every sample.
            for prompt, pm, reply, rm, adv in zip(inputs["prompt_ids"], inputs["prompt_mask"],
                    inputs["completion_ids"], inputs["completion_mask"], inputs["advantages"], strict=True):
                question = prompt_tokens[tuple(prompt[pm.bool()].tolist())]
                observed[question, tuple(reply[rm.bool()].tolist()), round(adv.item(), 6)] += 1
            return super().compute_loss(model, inputs, **kwargs)

    with TemporaryDirectory() as directory:
        trainer = CheckedTrainer(
            model=model, processing_class=tokenizer, reward_funcs=reward, train_dataset=data,
            args=GRPOConfig(output_dir=directory, use_cpu=not cuda, bf16=False, fp16=False,
                            per_device_train_batch_size=batch_size, num_generations=6, max_steps=1,
                            max_completion_length=16, temperature=0.9, top_p=1.0,
                            scale_rewards="none", beta=0, learning_rate=1e-5, weight_decay=0,
                            activation_checkpointing=False, report_to="none", save_strategy="no",
                            disable_tqdm=True, seed=seed),
        )
        trainer.remove_callback(PrinterCallback)
        assert trainer.accelerator.device.type == weight.device.type == device
        if cuda:
            torch.cuda.reset_peak_memory_stats()
            torch.cuda.synchronize()
        start = perf_counter_ns()
        result = trainer.train()
        if cuda:
            torch.cuda.synchronize()
        training_ns = perf_counter_ns() - start
        peak_bytes = torch.cuda.max_memory_allocated() if cuda else None
    assert result.global_step == 1 and len(records) == batch_size

    plain = make_reward(choices=choices)
    plain_scores = plain([r["reply"] for r in records], [questions[r["question"]][2] for r in records])
    for row, score in zip(records, plain_scores, strict=True):
        row["letter_only_score"] = score
    expected = Counter()
    for i in range(len(data)):
        group = [r for r in records if r["question"] == i]
        assert len(group) == 6
        scores = [r["score"] for r in group if r["score"] is not None]
        mean = sum(scores) / len(scores) if scores else 0.0
        for row in group:
            adv = 0.0 if row["score"] is None else row["score"] - mean
            row["advantage"] = round(adv, 6)
            expected[i, tuple(row["ids"]), row["advantage"]] += 1
    assert observed == expected
    delta = (weight.detach() - before).abs().max().item()
    assert torch.isfinite(weight).all()
    assert (delta > 0) == any(r["advantage"] != 0 for r in records)

    counts = Counter({name: 0 for name in ("correct", "wrong", "ungraded")})
    for row in records:
        counts[{1: "correct", 0: "wrong", None: "ungraded"}[row["score"]]] += 1
    return dict(seed=seed, device=device, gpu=torch.cuda.get_device_name() if cuda else None,
                cuda_runtime=torch.version.cuda if cuda else None, peak_cuda_allocated_bytes=peak_bytes,
                packages={n: version(n) for n in ("verimath", "trl", "torch", "transformers",
                     "accelerate", "datasets", "tokenizers")}, python=platform.python_version(),
                platform=platform.platform(), counts=dict(counts), scoring_ns=scoring_ns, training_ns=training_ns,
                clipped=sum(not r["ended"] for r in records), trainable_parameters=sum(p.numel() for p in
                     model.parameters() if p.requires_grad), max_query_weight_change=delta, samples=records)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model-dir", type=Path, help="use an existing local snapshot for offline training")
    parser.add_argument("--device", choices=("cpu", "cuda"), default="cpu")
    parser.add_argument("--questions", type=Path, help="JSON with choices and [question, option_values, key] rows for one batch")
    parser.add_argument("--score-by", choices=("label", "value"), default="label")
    parser.add_argument("--seeds", type=int, nargs="+", default=[43])
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    choices, questions = "ABCD", QUESTIONS
    if args.questions:
        batch = json.loads(args.questions.read_text(encoding="utf8"))
        choices, questions = batch["choices"], batch["questions"]
    model_dir = args.model_dir
    if model_dir is None:
        from huggingface_hub import snapshot_download

        model_dir = Path(snapshot_download(MODEL, revision=REVISION, allow_patterns=FILES, token=False))
    with (model_dir / "model.safetensors").open("rb") as weights:
        digest = hashlib.file_digest(weights, "sha256").hexdigest()
    reports = []
    for seed in args.seeds:
        print(f"Sampling {6*len(questions)} replies and taking one {args.device.upper()} optimizer step (seed {seed}).", flush=True)
        report = run(model_dir, seed, args.device, questions=questions, choices=choices, score_by=args.score_by)
        reports.append(report)
        for score in (1.0, 0.0, None):
            row = next((r for r in report["samples"] if r["score"] == score), None)
            if row:
                key = questions[row["question"]][2]
                print(f"Key {key} | reply {row['reply']!r} | reward {score} | advantage {row['advantage']:+.3f}")
        print(f"{report['counts']}, {report['clipped']} reached the token limit")
        print(f"Checked all {len(report['samples'])} training advantages. Max weight change {report['max_query_weight_change']:.8f}.")
        print(f"Trainer {report['training_ns']/1e9:.2f} s, grading {report['scoring_ns']/1e6:.3f} ms.")
        if report["gpu"]:
            print(f"{report['gpu']}, peak PyTorch allocation {report['peak_cuda_allocated_bytes']/2**30:.3f} GiB.")
    if args.output:
        result = dict(weights_sha256=digest, choices=choices, score_by=args.score_by, questions=questions, runs=reports)
        args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
