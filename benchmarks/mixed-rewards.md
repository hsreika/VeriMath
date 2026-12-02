# Per-question rubrics in a training batch

A duration question can require a unit while a multiple-choice question expects a letter. The fixed-policy callback ignores extra trainer columns. For a bare `45` against a key of `45`, it awards 1.0 even when a dataset column says that a label is required. The RC17 callback reads each question’s settings. On this row it returns `None`, and on a submission of `3/4 h` it awards 1.0. [Executable example](../docs/python.md#training-on-mixed-question-types) · [Terminal recording](../examples/mixed-rewards.cast)

## Field evaluation

We replayed 169 complete OpenR1 responses with 13 distinct rubrics. The sample combines the 76 previously reviewed tuple, set and interval responses, 28 question-declared quantities, and the trapezoidal approximation whose prompt specifies an error bound of 0.01. From each of the two pinned shards we added the first 32 first-generation responses whose question declares a choice alphabet and whose final selection the independent label reader can identify. The script checks both shard hashes. It shuffles the combined rows with seed 317 before scoring. [Answer-type review](answer-types.md) · [Choice label selection](choices.md) · [Quantity sample](units.md) · [Approximation and independent arithmetic](absolute-tolerance.md)

The JSONL CLI, Python scalar loop and both mixed-callback configurations returned the same ordered scores. There were **133 matches, two differences and 34 abstentions**. All 135 decisions agreed with the recorded answer labels or independent calculations against the supplied keys. This workload measures consistency across interfaces on selected mathematical forms. Each verifier uses the same Rust grading kernel. The labels supply a separate check on its decisions. [Driver](mixed_rewards.py) · [Input identities, digests and raw timings](mixed-rewards-results.json)

## Latency per 169-response rollout

| Implementation | Median | 95th percentile |
| --- | ---: | ---: |
| Python loop using one preassigned verifier per row | 2.79 ms | 3.60 ms |
| Mixed callback, default single worker | 3.15 ms | 5.08 ms |
| Mixed callback, four workers per active rubric | 2.23 ms | 3.16 ms |

Windows 11 x64, Ryzen 7 7840HS, CPython 3.12.16, release-mode Rust build. After one warm-up we rotated the order of the three methods across 21 timed sweeps. Every timed sweep checked the full ordered score vector. The scalar loop received its preassigned verifiers outside the timer. The callback received TRL-shaped columns and included rubric lookup, batching, grading and restoring row order inside the timer. All three reused their reference caches. Dataset I/O, trainer startup and model execution are outside the timed region. On this host, the default callback cost 0.36 ms more per rollout than the preassigned loop. Four workers reduced the median by 0.56 ms relative to that loop. Scheduling, batch composition and the number of recurring policies affect this tradeoff.

## Trainer and reproduction

The installed release-mode wheel passed 90 Python tests and 78 executable documentation examples. One CPU-only optimizer step used two different prompts, each with three controlled completions. The trainer itself passed the dataset columns to the callback. The matched duration and choice received advantages of +0.5, the wrong dimension and wrong choice received −0.5, and the unlabelled duration and ambiguous choice received zero. The example checks the advantages passed to the loss and verifies the model weights changed. This checks integration and ordering over one step. [Trainer code](../examples/trl_cpu_smoke.py) · [TRL custom rewards](https://huggingface.co/docs/trl/grpo_trainer#using-a-custom-reward-function)

Use Python 3.12 and install the source checkout. Supply the two original pinned shards. The driver checks the input hashes and writes the measurements and ordered score hash. The trainer uses the pinned CPU environment in the contribution guide. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet) · [Trainer dependencies](../CONTRIBUTING.md)

~~~sh
python -m pip install . pyarrow==26.0.1
python benchmarks/mixed_rewards.py shard0.parquet shard1.parquet --output local-results.json
python -m examples.trl_cpu_smoke --mixed
~~~
