"""Exercise veRL 0.9.1's configured reward manager with CPU tensors and a local tokenizer."""
import asyncio
from importlib.resources import files
from pathlib import Path

from hydra import compose, initialize_config_dir
import torch
from transformers import ByT5Tokenizer
from verl import DataProto
from verl.trainer.ppo.reward import load_reward_manager


def config(*overrides):
    callback = Path(__file__).with_name("verl_reward.py").resolve().as_posix()
    config_dir = str(files("verl").joinpath("trainer/config"))
    with initialize_config_dir(version_base=None, config_dir=config_dir):
        return compose(config_name="ppo_trainer", overrides=[
            "reward.reward_manager.name=naive", f'reward.custom_reward_function.path="{callback}"',
            "reward.custom_reward_function.name=compute_score", *overrides,
        ])


def manager(tokenizer, *overrides):
    return load_reward_manager(config(*overrides), tokenizer)


def eos_manager(tokenizer, *overrides):
    path = Path(__file__).with_name("verl_eos_manager.py").resolve().as_posix()
    return manager(tokenizer, "reward.reward_manager.source=importlib",
                   "reward.reward_manager.name=EosRewardManager",
                   f'reward.reward_manager.module.path="{path}"', *overrides)


def batch(tokenizer, rows):
    """Create a right-padded batch and preserve the exact submitted text through decoding."""
    answers = [answer for key, answer in rows]
    tokens = tokenizer(answers, padding=True, return_tensors="pt", return_attention_mask=True)
    for ids, mask, answer in zip(tokens.input_ids, tokens.attention_mask, answers, strict=True):
        assert tokenizer.decode(ids[mask.bool()], skip_special_tokens=True) == answer
    prompts = torch.ones((len(rows), 1), dtype=torch.long)
    return DataProto.from_dict(
        tensors={"prompts": prompts, "responses": tokens.input_ids,
                 "attention_mask": torch.cat((torch.ones_like(prompts), tokens.attention_mask), dim=1)},
        non_tensors={"data_source": ["math"] * len(rows),
                     "reward_model": [{"ground_truth": key} for key, answer in rows]},
    )


async def grade(reward_manager, data):
    outputs = await asyncio.gather(*(reward_manager.run_single(data[i:i + 1]) for i in range(len(data))))
    scores = [row["reward_score"] for row in outputs]
    tensor = reward_manager.assemble_rm_scores(data, scores)
    return tensor, [row["reward_extra_info"] for row in outputs]


async def main():
    tokenizer = ByT5Tokenizer(clean_up_tokenization_spaces=False)
    strict = manager(tokenizer)
    policy = manager(tokenizer, "+reward.custom_reward_function.reward_kwargs.ungraded_score=0.0")
    rows = [("1/2", r"Therefore \boxed{0.5}."), ("2", "3"), ("1", "x/x")]
    data = batch(tokenizer, rows)
    tensor, details = await grade(policy, data)
    expected = torch.zeros_like(tensor)
    ends = data.batch["attention_mask"][:, 1:].sum(dim=1) - 1
    expected[torch.arange(len(rows)), ends] = torch.tensor([1.0, 0.0, 0.0])
    assert torch.equal(tensor, expected)
    assert [(r["verimath_status"], r["verimath_decided"]) for r in details] == [
        ("equivalent", True), ("not_equivalent", True), ("unsupported_expression", False)]
    print("Configured rewards:", [(r["score"], r["verimath_status"]) for r in details])

    for worker, item, error, message in (
        (strict, data[2:3], ValueError, "ungraded submission"),
        (policy, batch(tokenizer, [("1/0", "1")]), RuntimeError, "expected"),
        (policy, batch(tokenizer, [("1", "2^1000000")]), RuntimeError, "actual"),
    ):
        try:
            await worker.run_single(item)
        except error as exc:
            assert message in str(exc), exc
            print("Propagated:", exc)
        else:
            raise AssertionError("Expected the manager to propagate the error")
    print("CPU reward tensor and grading policies passed.")

    # Masked padding may itself contain EOS. Only the last generated ID counts.
    partial = batch(tokenizer, [("1", "1")])
    partial.batch["attention_mask"][0, -1] = 0
    eos_policy = eos_manager(tokenizer, "+reward.custom_reward_function.reward_kwargs.ungraded_score=0.25")
    for sample, ended, reward in [(batch(tokenizer, [("1", "1")]), True, 1.0), (partial, False, 0.25)]:
        tensor, details = await grade(eos_policy, sample)
        assert tensor.sum().item() == reward
        assert details[0]["verimath_ended"] == ended and details[0]["verimath_decided"] == ended
    try:
        await eos_manager(tokenizer).run_single(partial)
    except ValueError as error:
        assert "without an EOS token" in str(error)
    else:
        raise AssertionError("Expected the strict manager to raise on an unfinished answer")
    partial.non_tensor_batch["reward_model"][0] = {"ground_truth": "1/0"}
    try:
        await eos_policy.run_single(partial)
    except RuntimeError as error:
        assert "expected" in str(error)
    else:
        raise AssertionError("An unfinished answer hid a broken reference")
    print("Checked real EOS, masked EOS padding, strict policy and reference precedence.")


if __name__ == "__main__":
    asyncio.run(main())
