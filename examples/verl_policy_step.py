"""Follow two Parquet answer keys through veRL rewards, GRPO and one CPU policy update."""
import argparse
import asyncio
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from omegaconf import OmegaConf
import pyarrow as pa
import pyarrow.parquet as pq
import torch
from transformers import ByT5Tokenizer, GPT2Config, GPT2LMHeadModel
from verl.trainer.ppo.core_algos import get_adv_estimator_fn, get_policy_loss_fn
from verl.utils.dataset.rl_dataset import RLHFDataset
from verl.workers.config.actor import ActorConfig
from verl.workers.config.optimizer import FSDPOptimizerConfig, build_optimizer

from verl_cpu_smoke import batch, grade, manager


def read_prompts(tokenizer, directory, area_keys=None):
    if area_keys:
        areas = ["22", "94"] if area_keys == "accepted" else "22"
        measurement = ("A box has positive integer edges x, y, z with xy=xz+3 and yz=xy+xz-7. "
                       "Give a possible surface area in square centimetres.",
                       {"expected": areas, "unit": "cm²", "require_unit": True})
    else:
        measurement = ("Convert 0.75 hours to minutes. Include units.",
                       {"expected": "45", "unit": "min", "require_unit": True})
    # Arrow uses one type for the expected column across both questions.
    choice = ["B"] if area_keys == "accepted" else "B"
    questions = [measurement, ("Choose the second label from A, B, C.", {"expected": choice, "choices": "ABC"})]
    rows = [{"data_source": "math", "prompt": [{"role": "user", "content": question}],
             "reward_model": {"ground_truth": rubric}} for question, rubric in questions]
    path = Path(directory) / "questions.parquet"
    pq.write_table(pa.Table.from_pylist(rows), path)
    dataset = RLHFDataset([str(path)], tokenizer, OmegaConf.create({"filter_overlong_prompts": False}))
    return [dataset[i] for i in range(len(dataset))]


async def main(area_keys=None):
    torch.manual_seed(43)
    torch.set_num_threads(1)
    tokenizer = ByT5Tokenizer(clean_up_tokenization_spaces=False)
    with TemporaryDirectory() as directory:
        questions = read_prompts(tokenizer, directory, area_keys)

    group = np.array([0, 1, 0, 1, 0, 1])
    answers = ["3/4 h", "A", "45 kg", "B", "45", "(B)"]
    if area_keys:
        answers[::2] = ["22 cm²", "94 cm²", "23 cm²"]
    keys = [questions[i]["reward_model"]["ground_truth"] for i in group]
    data = batch(tokenizer, list(zip(keys, answers, strict=True)))
    options = ["reward.custom_reward_function.name=compute_score_from_rubric",
               "+reward.custom_reward_function.reward_kwargs.ungraded_score=0.25"]
    if area_keys:
        options.append("+reward.custom_reward_function.reward_kwargs.include_reference_index=true")
    scorer = manager(tokenizer, *options)
    rewards, details = await grade(scorer, data)
    mask = data.batch["attention_mask"][:, 1:].bool()
    scores = rewards.sum(dim=-1)
    expected_scores = [1, 0, 0, 1, 0.25, 1]
    if area_keys:
        accepted = area_keys == "accepted"
        expected_scores = [1, 0, int(accepted), 1, 0, 1]
        indices = [d["verimath_reference_index"] for d in details]
        assert indices == [1, 1, 2 if accepted else 1, 1, 1, 1]
        print("Selected reference positions:", indices)
    assert scores.tolist() == expected_scores
    assert [d["verimath_decided"] for d in details] == [s != 0.25 for s in expected_scores]
    assert torch.equal(rewards.gather(1, (mask.sum(dim=1) - 1)[:, None]).flatten(), scores)
    print("Ordered terminal rewards:", scores.tolist())

    advantages, _ = get_adv_estimator_fn("grpo")(rewards, mask, group, norm_adv_by_std_in_grpo=False)
    centered = torch.tensor(expected_scores, dtype=advantages.dtype)
    for question in np.unique(group):
        members = group == question
        centered[members] -= centered[members].mean()
    torch.testing.assert_close(advantages, centered[:, None] * mask)
    print("Group-centered advantages:", [round(float(v), 4) for v in advantages[:, 0]])

    prompts = tokenizer([questions[i]["raw_prompt"][0]["content"] for i in group], padding=True,
                        padding_side="left", add_special_tokens=False, return_tensors="pt")
    response = data.batch["responses"]
    ids = torch.cat([prompts.input_ids, response], dim=1)
    attention = torch.cat([prompts.attention_mask, mask], dim=1)
    model = GPT2LMHeadModel(GPT2Config(vocab_size=len(tokenizer), n_layer=1, n_head=1, n_embd=16,
                                       n_positions=ids.size(1), bos_token_id=None, eos_token_id=tokenizer.eos_token_id,
                                       pad_token_id=tokenizer.pad_token_id, attn_pdrop=0, resid_pdrop=0, embd_pdrop=0))
    optimizer = build_optimizer(model.parameters(), FSDPOptimizerConfig(lr=0.001, weight_decay=0))
    config = ActorConfig(strategy="fsdp", rollout_n=3, ppo_micro_batch_size_per_gpu=len(group))
    loss_fn = get_policy_loss_fn(config.policy_loss.loss_mode)

    def response_log_probs():
        logits = model(ids, attention_mask=attention, position_ids=(attention.cumsum(1) - 1).clamp_min(0)).logits
        # The preceding position predicts each response token.
        logits = logits[:, prompts.input_ids.size(1) - 1:-1]
        return logits.log_softmax(-1).gather(2, response.unsqueeze(2)).squeeze(2)

    log_probs = response_log_probs()
    old = log_probs.detach()
    before = model.get_input_embeddings().weight.detach().clone()
    loss, _ = loss_fn(old, log_probs, advantages, mask, config=config)
    loss.backward()
    grad = model.get_input_embeddings().weight.grad
    assert torch.isfinite(grad).all() and grad.norm() > 0
    optimizer.step()
    with torch.no_grad():
        after_loss, _ = loss_fn(old, response_log_probs(), advantages, mask, config=config)
        delta = (model.get_input_embeddings().weight - before).abs().max().item()
    assert delta > 0 and torch.isfinite(after_loss) and after_loss < loss.detach()
    print(f"One CPU AdamW update: clipped policy loss {loss.item():.6f} -> {after_loss.item():.6f}, "
          f"maximum embedding change {delta:.6f}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--area-keys", choices=("single", "accepted"),
                        help="compare stored and reviewed area keys on the same fixed responses")
    asyncio.run(main(parser.parse_args().area_keys))
