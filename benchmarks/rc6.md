# VeriMath 0.1.0rc6 measurements

On Windows 11 x64, RC6 scored a 280-answer ASCII rollout of 8,826,626 input bytes in **0.396 ms median**. The RC5 example rejected the same rollout at the 8 MiB native batch limit. All timings include the Python callback, native verification and materialization of the ordered reward list.

## Training rollouts

| Rollout | Pairs | RC5 median / p95, ms | RC6 median / p95, ms |
| --- | ---: | ---: | ---: |
| Short answers | 512 | 0.355 / 0.476 | 0.464 / 0.570 |
| Long ASCII completions | 280 | Batch rejected | 0.396 / 0.459 |
| Long Unicode completions | 280 | Batch rejected | 0.549 / 0.766 |

Each rollout cycles through the same three completion strings for one reference, with a match, a mismatch and an unsupported answer. The Unicode rollout contains 10,086,626 input bytes. Each successful run includes one warm-up and 21 timed calls. Every ordered score is checked against the fixture after stopping the clock. Short rollouts cost an additional 0.109 ms median on this host. Reusing identical string objects and references favors caches. These timings cover the reward function only. [Driver](trl_rollouts.py) · [RC5 samples](trl-rc5.json) · [RC6 samples](trl-rc6.json)

## Comparing mathematical verification

The common batch contains eight repetitions of 16 distinct, labelled fraction and polynomial pairs. The serial path uses the same reference cache and Python loop for each engine. The faster native path uses four workers and returns 128 verdicts across the Python boundary in one call. The runner checks all 128 ordered results on every measured batch and propagates exceptions.

| Engine and entry point | Median, ms per 128 pairs |
| --- | ---: |
| VeriMath RC6, serial | 0.343 |
| VeriMath RC6, native batch | 0.133 |
| Math-Verify 0.9.0, serial | 127.737 |
| Math-Verify main ba3d3aa, serial | 116.224 |
| Math-Verify PR 92 eb44afc, serial | 120.326 |
| MathHook 0.1.4, serial | 96.518 |
| SymPy 1.14.0, serial | 28.637 |

For plain integer strings, Python's built-in `int` comparison took 0.300 µs median against VeriMath's 1.900 µs. For the degree-16 polynomial, a separate native test measured 28 allocations for two fresh parses, 14 with a prepared reference and zero with both values prepared. All nine allocation counts and byte totals matched the previous recorded run. [Raw comparison report](results-rc6.json) · [Fixture and allocation details](README.md)

## Real boxed integer answers

The scan used the first OpenR1 **all/train** shard at revision `e4e141ec9dea9f8326f4d347be56105859b2bd68`. We read rows in order, selected the first generation per question with a standalone terminal boxed integer and compared it to a plain integer reference using Python integers. We checked the question and final response for single-answer comparability. Five digit-only references represented multiple answers, subparts or a different answer convention. Their IDs and reasons remain in the manifest. We continued through index 2297 to obtain 12 reviewed matches and 12 reviewed mismatches. The selection uses no upstream judge flags.

| Answer-pair review | Equivalent | Different | Abstained |
| --- | ---: | ---: | ---: |
| Equal integers | 12 | 0 | 0 |
| Different integers | 0 | 12 | 0 |
| Withheld | 0 | 2 | 3 |

The two decisions on withheld rows show a downstream risk. VeriMath can compare the literal digits of a concatenated reference or an option number even when the question expects several answers. Training data needs a reliable reference format. This single-review, mismatch-enriched sample measures agreement on interpretable answer pairs. It cannot estimate population accuracy or certify the original solutions. The earlier stratified sample remains available for overall coverage. [Source dataset](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k) · [Input hashes and review](openr1-integers.json) · [Per-row outcomes](openr1-integer-results.json)

## Tests and reproduction

Local release-mode checks ran on an AMD Ryzen 7 7840HS (8 cores / 16 logical CPUs), Windows 11 build 26200, CPython 3.12.16 and rustc 1.100.1. The Rust suite passed 9 tests and the wheel passed 25 Python tests, including generated differential checks. A strict mypy 2.4.1 consumer check exercised the installed grading and reward APIs. A real CPU GRPO step with TRL 1.19.0 produced advantages of +0.5, −0.5 and 0.0 for the correct, incorrect and ungraded completions. The smoke also checked that optimizer weights changed. [Trainer setup](../CONTRIBUTING.md) · [Type-check fixture](../tests/typing_api.py)

With the release wheel installed, run the following from the checkout. The comparative suite uses the environments, commits and warm-ups in the [benchmark setup](README.md#reproduce). Serial results use nine measured batches and native results use fifteen. Timings reflect one host with uncontrolled scheduling.

~~~sh
python -m pytest -q tests
python -m mypy --strict --python-version 3.10 tests/typing_api.py
python -m examples.trl_cpu_smoke
python benchmarks/run.py --rounds 12 --math-verify-src .tools/math-verify --math-verify-src .tools/math-verify-pr92 --output benchmarks/results-rc6.json
python benchmarks/trl_rollouts.py --output benchmarks/trl-rc6.json
cargo bench --locked --bench allocations
~~~

To reproduce RC5's callback timings, install the RC5 wheel in a separate environment and pass `--example path/to/rc5/examples/trl_reward.py --output benchmarks/trl-rc5.json` to the rollout driver. To regenerate the field evaluation, install `pyarrow==26.0.1`, download the pinned shard and run the command below. The driver verifies the file's SHA-256 before reading it. Omitting `--select` replays the recorded manifest. [Pinned Parquet shard, 201 MiB](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet)

~~~sh
python benchmarks/openr1_integers.py --select path/to/train-00000-of-00020.parquet
~~~
