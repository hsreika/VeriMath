"""Run one offline GRPO optimizer step with three fixed mathematical answers."""
from tempfile import TemporaryDirectory

import torch
from datasets import Dataset
from tokenizers import Tokenizer
from tokenizers.models import WordLevel
from transformers import GPT2Config, GPT2LMHeadModel, PreTrainedTokenizerFast
from trl import GRPOConfig, GRPOTrainer

from verimath.trl import make_reward


def main(*, choices=False, final_line=False, answer_type=None, tolerance=False, unit=False):
    torch.manual_seed(43)
    torch.set_num_threads(1)
    if answer_type:
        truth, answers = {
            "tuple": ("(1,2)", ["(1,2)", "(2,1)", "2"]),
            "set": ("{1,2}", ["{2,1,2}", "{2}", "(1,2)"]),
            "interval": ("(0,1)", ["0<x<1", "[0,1)", "1"]),
        }[answer_type]
        reward = make_reward(answer_type=answer_type)
    elif unit:
        truth, answers = "45", ["3/4 h", "45 kg", "45"]
        reward = make_reward(unit="min", require_unit=True)
    elif tolerance:
        truth, answers = "0.6956", ["0.70", "0.71", "x"]
        reward = make_reward(abs_tol="0.01")
    elif final_line:
        truth = "1"
        answers = ["Trying 2.\nFinal answer: 1", "Final answer: 2", r"Do not submit \boxed{1}."]
        reward = make_reward(extraction="final_line")
    else:
        answers = ["B", "C", "B/C"] if choices else ["1", "2", "1/0"]
        truth = answers[0]
        reward = make_reward(choices="ABCD") if choices else make_reward()
    tokens = ["<pad>", "<eos>", "<unk>", "answer", *answers]
    tokenizer = PreTrainedTokenizerFast(
        tokenizer_object=Tokenizer(WordLevel(dict(zip(tokens, range(len(tokens)))), unk_token="<unk>")),
        pad_token="<pad>", eos_token="<eos>", unk_token="<unk>",
    )
    model = GPT2LMHeadModel(GPT2Config(
        vocab_size=len(tokens), n_layer=1, n_head=1, n_embd=16, n_positions=8,
        bos_token_id=None, eos_token_id=1, pad_token_id=0,
    ))

    def rollout(prompts, trainer):
        assert prompts == ["answer"] * 3
        return {
            "prompt_ids": [tokenizer.encode(prompt) for prompt in prompts],
            "completion_ids": [tokenizer.encode(answer) + [tokenizer.eos_token_id] for answer in answers],
            "logprobs": None,
        }

    observed = {}

    class ObservedGRPOTrainer(GRPOTrainer):
        def compute_loss(self, model, inputs, **kwargs):
            decoded = tokenizer.batch_decode(inputs["completion_ids"], skip_special_tokens=True)
            observed.update(zip(decoded, inputs["advantages"].detach().cpu().tolist(), strict=True))
            return super().compute_loss(model, inputs, **kwargs)

    before = model.get_input_embeddings().weight.detach().clone()
    with TemporaryDirectory() as output_dir:
        trainer = ObservedGRPOTrainer(
            model=model, processing_class=tokenizer, reward_funcs=reward,
            train_dataset=Dataset.from_dict({"prompt": ["answer"], "ground_truth": [truth]}),
            rollout_func=rollout,
            args=GRPOConfig(
                output_dir=output_dir, use_cpu=True, bf16=False, fp16=False, beta=0,
                num_generations=3, per_device_train_batch_size=3, max_steps=1,
                max_completion_length=2, scale_rewards="none", report_to="none",
                save_strategy="no", disable_tqdm=True, seed=43,
            ),
        )
        result = trainer.train()
    assert result.global_step == 1
    assert observed == dict(zip(answers, [0.5, -0.5, 0.0], strict=True)), observed
    weights = model.get_input_embeddings().weight.detach()
    assert torch.isfinite(weights).all() and not torch.equal(before, weights)
    print(f"Verified optimizer step {result.global_step} with advantages {observed}")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--unit", action="store_true", help="require a labelled duration")
    modes.add_argument("--tolerance", action="store_true", help="test rational answers with an absolute error bound")
    modes.add_argument("--choices", action="store_true", help="test a single-choice rollout")
    modes.add_argument("--final-line", action="store_true", help="require a declared final answer")
    modes.add_argument("--answer-type", choices=("tuple", "set", "interval"), help="test typed mathematical answers")
    main(**vars(parser.parse_args()))
