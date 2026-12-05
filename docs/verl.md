# Grade a veRL rollout

Use VeriMath as a file-based reward function for veRL 0.9.1’s `naive` reward manager. Each model response goes through completion extraction. The answer key uses strict parsing. The example works with the stable PyPI package. [Reward callback](../examples/verl_reward.py) · [veRL reward function configuration](https://verl.readthedocs.io/en/latest/preparation/reward_function.html)

## Connect an existing run

Install VeriMath in the Python environment on each reward worker. Save `examples/verl_reward.py` at a path every worker can read. Add these overrides to your veRL training command, replacing the example path with yours.

~~~sh
reward.reward_manager.name=naive \
reward.custom_reward_function.path=/shared/verl_reward.py \
reward.custom_reward_function.name=compute_score
~~~

Supply the key as text in `reward_model.ground_truth`. For a key of `"1/2"`, a response ending with `Final answer: 0.5` on its own line earns credit. A terminal `\boxed{0.5}` also works. An exact match earns 1.0. A definite difference earns 0.0.

For a run with a single multiple-choice rubric, add `+reward.custom_reward_function.reward_kwargs.choices=ABCD`. The same configuration accepts `variable` and `answer_type`. The callback takes its rubric from the run configuration. It ignores optional rollout metadata. [Supported answer types](python.md#declaring-the-answer-type)

## Decide how to handle ungraded answers

By default the callback raises when a submission cannot be graded. veRL builds a numeric tensor and requires a score for each completed response. If your training objective assigns an ungraded submission zero reward, opt in with this override.

~~~sh
+reward.custom_reward_function.reward_kwargs.ungraded_score=0.0
~~~

| Submission for key `1` | Reward with that override | `verimath_status` | `verimath_decided` |
| --- | ---: | --- | --- |
| `1.0` | 1.0 | `equivalent` | true |
| `2` | 0.0 | `not_equivalent` | true |
| `x/x` | 0.0 | `unsupported_expression` | false |

The fallback accepts a finite number from 0 through 1. That value participates in the training objective. An invalid key, an exhausted work budget or another operational failure raises even with the fallback enabled. The manager returns the decision flag and status in `reward_extra_info` for separate counting.

## Train on questions with different grading rules

Use `reward.custom_reward_function.name=compute_score_from_rubric` with the callback from this checkout. Put an object in each row's `reward_model.ground_truth`. These two keys can share a Parquet column and a training batch.

~~~json
{"expected": "45", "unit": "min", "require_unit": true}
~~~

~~~json
{"expected": "B", "choices": "ABC"}
~~~

Every rubric requires an `expected` answer string or a list of accepted answer strings. Optional fields are `variable`, `choices`, `answer_type`, `unit`, `require_unit`, `abs_tol` and `extraction`. An ordinary math problem can use just `{"expected": "1/2"}`. Null struct fields take their defaults. Set `ungraded_score` in the run configuration. Unknown key fields and invalid rubrics raise errors.

In the CPU environment below, run `python examples/verl_policy_step.py`. It loads two questions through veRL's Parquet dataset, grades six fixed replies, computes veRL's group-relative advantages and takes one AdamW step on a small, randomly initialized GPT-2. For the duration question, the three rewards are 1 for `3/4 h`, 0 for `45 kg` and the chosen fallback of 0.25 for a bare `45`. Subtracting their group mean gives the bare answer an advantage of −1/6. A numeric fallback can therefore train against an ungraded answer. [Runnable example](../examples/verl_policy_step.py) · [Field benchmark and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/verl-rewards.md#mixed-rubrics)

## Give credit for any accepted answer

Pass a list of 1–64 strings as the fixed callback’s `ground_truth` or as the rubric’s `expected` field. For example, a box with integer side lengths can have either of two surface areas under the conditions in the question. [Question and derivation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/metric-area.md#a-single-key-misses-a-possible-area)

~~~json
{"expected": ["22", "94"], "unit": "cm²", "require_unit": true}
~~~

When storing a list-valued `expected` column in Parquet, put single keys in one-item lists too. To record which key supplied the verdict, add this run setting.

~~~sh
+reward.custom_reward_function.reward_kwargs.include_reference_index=true
~~~

Read `verimath_reference_index` alongside the score. Positions start at 1. A response of `94 cm²` earns 1.0 with index 2. A response of `23 cm²` earns 0.0 with index 1. All keys are validated before credit is awarded. A malformed key raises a grading error even if another key matches. When every comparison is a mismatch the index identifies the first one. If a comparison is undecided and none match, the score follows the configured ungraded policy. The index in that case identifies the first undecided comparison.

The CPU example reads the keys from Parquet and runs the same replies through veRL’s GRPO calculation and one optimizer step. [Measured rewards, training effects and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/verl-rewards.md#several-accepted-answers)

~~~sh
python examples/verl_policy_step.py --area-keys single
python examples/verl_policy_step.py --area-keys accepted
~~~

## Run the CPU check

From a checkout, use a fresh Python 3.12 environment. Install the public wheel and the pinned CPU dependencies, then run the manager without downloading a model.

~~~sh
python -m pip install verimath
python -m pip install torch==2.11.0 --index-url https://download.pytorch.org/whl/cpu
python -m pip install verl==0.9.1 transformers==5.9.0 ray==2.60.1
python examples/verl_cpu_smoke.py
~~~

The check uses veRL’s packaged reward configuration and callback loader, a local ByT5 tokenizer and a padded CPU tensor. It checks the terminal-token rewards, the diagnostic attached to each response, and error propagation. [CPU smoke test](../examples/verl_cpu_smoke.py) · [OpenR1 benchmark and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/verl-rewards.md)

## Grade with two workers

In a veRL run, set `reward.num_workers=2` to let `RewardLoopManager` divide a batch between two Ray actors. Both workers need the wheel, the callback file at the same path and access to the configured tokenizer. Reward metadata on the returned `DataProto` follows input order. At index `i`, read `non_tensor_batch["verimath_status"][i]` alongside `batch["rm_scores"][i]`. The score occupies the last response token. [veRL 0.9.1 reward loop](https://github.com/verl-project/verl/blob/1876b06d0a3e4e71e06230be10af14492ca8a75b/verl/experimental/reward_loop/reward_loop.py)

Run the following check from the checkout with the CPU dependencies above. It starts a local Ray runtime on loopback and writes a tokenizer to a temporary directory.

~~~sh
python examples/verl_workers.py
~~~

The example submits three differently sized responses to two workers. The configured fallback of `0.25` distinguishes an ungraded submission from a definite mismatch in both the reward tensor and the metadata. An invalid key or an exhausted arithmetic budget propagates to the caller. Those workers can grade a subsequent batch. Losing an actor fails the batch with `RayActorError`, so the caller can abandon the rollout or recreate the reward workers before retrying. Under the strict policy, the workers reject a missing unit, then grade a duration and a choice from their respective answer keys. The check covers worker processes on one CPU host. [Runnable check](../examples/verl_workers.py) · [Worker timings and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/verl-workers.md)

## Require a completed model response

For single-turn rollouts that retain the tokenizer’s end-of-sequence (EOS) token, use the EOS-aware manager. It distinguishes a numeric prefix cut off by the token budget from a completed answer. Copy the manager file alongside the existing reward callback and add these overrides. [Download the manager](https://raw.githubusercontent.com/hsreika/VeriMath/v0.1.0/examples/verl_eos_manager.py) · [Download the callback](https://raw.githubusercontent.com/hsreika/VeriMath/v0.1.0/examples/verl_reward.py)

~~~sh
reward.reward_manager.source=importlib \
reward.reward_manager.name=EosRewardManager \
reward.reward_manager.module.path=/shared/verl_eos_manager.py \
reward.custom_reward_function.path=/shared/verl_reward.py \
reward.custom_reward_function.name=compute_score
~~~

The manager checks the last unmasked response token. Padding may share the EOS token ID. Supply single-turn, right-padded responses and a tokenizer with one EOS ID. If your serving backend strips EOS or ends on a stop string, use the ordinary manager or retain the stop information first. The strict policy raises on a truncated response. With an explicit numeric `ungraded_score`, a truncated response has `verimath_status="inconclusive"`, `verimath_decided=False` and `verimath_ended=False`. Invalid references and operational failures still raise.

A numeric fallback enters the stock trainer as a score. The generated-response example instead filters on `verimath_decided` before computing both group means and policy loss. Groups with fewer than two graded responses are skipped. [Measured training effect and reproduction](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/verl-rewards.md#grading-token-limited-generations)
