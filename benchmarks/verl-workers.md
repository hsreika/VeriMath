# veRL reward worker scaling

Two local Ray actors graded the same 24 reviewed OpenR1 responses as a single actor and the in-process veRL reward manager. Each path produced 12 matches, 12 differences and the expected terminal-token score in every row. The batch contained 194,150 response tokens. One actor took 54.1 ms per warm batch at the median. Two actors took 43.5 ms. In-process execution was the fastest configuration on this host. [Samples and package versions](verl-workers-windows.json) · [Recorded run](../examples/verl-workers.cast)

| Execution path | Median for 24 responses | p95 | Startup through first verified batch |
| --- | ---: | ---: | ---: |
| In-process naive manager | 38.9 ms | 40.1 ms | Unmeasured |
| Reward loop, one Ray actor | 54.1 ms | 55.7 ms | 9.05 s |
| Reward loop, two Ray actors | 43.5 ms | 44.5 ms | 9.18 s |

The actor runs use veRL 0.9.1’s `RewardLoopManager.compute_rm_score` path. It splits a tokenized `DataProto`, sends the chunks to worker processes, collects their results, and assembles a CPU tensor and per-row diagnostics. Each actor loads a local tokenizer and the callback from the checkout, using the public RC33 wheel. Two CPUs were available to Ray in both runs. A separate three-row smoke test checks that veRL removes batch padding and restores input order. [Runner](verl_worker_scaling.py) · [veRL reward loop at the tested version](https://github.com/verl-project/verl/blob/1876b06d0a3e4e71e06230be10af14492ca8a75b/verl/experimental/reward_loop/reward_loop.py)

## What happens when grading fails

The smoke test places the failing item in the second worker’s chunk. Each check goes through the same trainer-facing call.

| Condition | Caller observed |
| --- | --- |
| Unsupported submission, explicit fallback of 0.25 | Reward 0.25, status `unsupported_expression` and `verimath_decided=False` |
| Unsupported submission, default strict policy | Remote `ValueError` |
| Invalid reference or exhausted arithmetic budget, numeric fallback enabled | Remote `RuntimeError` identifying the operand. The same workers then graded another valid batch. |
| One local actor terminated before the next call | `RayActorError` for the batch |

These observations cover CPU worker processes on one machine. Network transport between hosts, GPU generation, optimizer behavior and automatic recovery after losing a node remain outside this measurement. [CPU smoke test](../examples/verl_workers.py)

## Reproduce

Use the CPU environment in the veRL guide. The benchmark took the same pinned shard, tokenizer and reviewed rows as the earlier in-process evaluation. It verifies the input hashes before testing and checks scores and statuses against the review after every timed batch. [Environment setup](../docs/verl.md#run-the-cpu-check) · [Reviewed data, downloads and provenance](verl-rewards.md#reproduce-the-measurement)

~~~sh
HF_HUB_OFFLINE=1 OMP_NUM_THREADS=1 RAY_USAGE_STATS_ENABLED=0 python benchmarks/verl_worker_scaling.py shard.parquet tokenizer.json --output local-worker-times.json
~~~

The recorded run used Windows 11 x64, AMD Ryzen 7 7840HS, CPython 3.12.16, VeriMath RC33, veRL 0.9.1, Ray 2.60.1, Torch 2.11.0 CPU and Transformers 5.9.0. Inputs were tokenized once. For each configuration, the first batch warmed the manager and 21 further batches supplied the timings. The table uses the 11th and 20th ordered observations. The in-process loop ran first, then one actor and then two actors in separate local Ray instances. Each startup time is one observation including saving the tokenizer, starting Ray, creating actors and receiving the first result. Host and filesystem caches could persist. Timing excludes validation and fixture preparation. The worker numbers include scheduling, data transfer, token decoding, grading and assembly.
