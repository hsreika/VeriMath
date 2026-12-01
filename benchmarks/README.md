# Benchmark record · 2 December 2026

On one Windows 11 machine (AMD Ryzen 7 7840HS, 8 cores / 16 logical CPUs), VeriMath processed the 128-pair serial batch in **0.325 ms**. Math-Verify 0.9.0 took **77.790 ms**. Both returned the expected verdict on every distinct scalar pair. The batch consists of eight repetitions of 16 small, manually labelled pairs. This result supports repeated grading inside the documented fragment.

| Python entry point | Fraction median, µs | Polynomial median / p95, µs | Both operands cached, median µs | Serial 128-pair median, ms | Peak working set, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| VeriMath release build | 2.10 | 3.75 / 5.20 | 0.40 | 0.325 | 28.08 |
| Math-Verify 0.9.0 | 820.65 | 3,191.55 / 6,321.40 | 21.10 | 77.790 | 71.61 |
| Math-Verify main ba3d3aa | 829.75 | 3,251.60 / 6,348.40 | 25.70 | 77.459 | 71.41 |
| Math-Verify PR #92 eb44afc | 799.40 | 3,164.05 / 6,041.10 | 19.00 | 80.657 | 71.16 |
| MathHook 0.1.4 | 594.85 | 619.80 / 762.60 | 2.85 | 85.104 | 30.86 |
| SymPy 1.14.0 | 193.75 | 224.30 / 360.30 | 2.50 | 26.214 | 61.17 |
| Python Fraction, rational literals only | 1.80 | — | 0.40 | — | 26.89 |

The first two timing columns use a bounded reference cache. The both-cached column uses the common scalar subset for each engine and a cache for both normalized operands. Fraction sees only literal fractions. A dedicated integer check with Python int took 0.20 µs against VeriMath's 1.80 µs. Simple format-specific equality can be a better fit when the producer guarantees the format.

The first fraction pair after initialization took 44.8 µs in VeriMath and 53.7 ms in Math-Verify. Warm reference preparation on that pair took 1.4 and 75.6 µs respectively. TeXForm 0.12.0 parsed the scalar fixture strings into documents in a median 1.6 µs. That measurement excludes mathematical comparison.

On the same 128-pair workload the four-worker native batch, including conversion of results back to Python booleans, took 0.134 ms. On 1,024-pair batches the 1, 2, 4 and 8 worker configurations produced 0.43, 0.78, 1.33 and 1.98 million pairs per second respectively. Those scaling figures include materializing Python result objects. More workers and longer inputs change the memory and latency tradeoff.

## Correctness and coverage

The four relation fixtures distinguish an open endpoint, a reversed chain, a redundant true link and true versus false constant equations. VeriMath decided all four correctly. Math-Verify returned one correct verdict, one false positive, one false negative and one exception. Both engines passed the 16 shared scalar fixtures. The malformed candidate produced an ungraded VeriMath result. Repetitions of a fixture do not constitute independent correctness evidence.

Under the default limits, the 49-row [contract corpus](../fixtures/contract.json) contains 19 equivalences, eight differences, five inconclusive cases, 11 unsupported inputs, five parse failures and one resource limit. The Rust corpus check requires every labelled status to match. Additional property tests use Fraction, SymPy and complete rational cell decomposition for affine chains.

On 24 consecutive OpenR1 default/train generations, input sizes ranged from 4,058 to 51,263 UTF-8 bytes. VeriMath made **7/24 decisions (29%)**. It returned six equivalent, one different, four inconclusive, twelve unsupported and one parse failure. Nine reference expressions were already outside the grammar. This is a small ordered convenience sample from a dataset filtered using upstream judges. It measures coverage and extraction behavior. It does not estimate model accuracy. The data card gives Apache-2.0 and identifies the generations as DeepSeek-R1 outputs. Only hashes, row identifiers and measurements are stored here. [Dataset card](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k) · [Row-level results](openr1-results.json)

## Reproduce

Build the Python binding in release mode and install [the benchmark dependencies](requirements.txt) in the same environment. These commands assume an activated environment with Rust and Git on PATH.

~~~sh
python -m pip install -r benchmarks/requirements.txt
maturin develop --release --locked
git clone https://github.com/huggingface/Math-Verify .tools/math-verify
git -C .tools/math-verify checkout ba3d3aaff23b3f4cac7a14672b4f6e293d97c98b
git -C .tools/math-verify fetch origin pull/92/head
git -C .tools/math-verify worktree add --detach ../math-verify-pr92 eb44afc815f1ed9d10a91836c2246b8c17c3da97
python benchmarks/run.py --rounds 12 --math-verify-src .tools/math-verify --math-verify-src .tools/math-verify-pr92
python benchmarks/openr1.py
~~~

The [raw report](results.json) includes compiler, dependency and OS versions, corpus SHA-256, uncached, reference-cached and both-cached timings, distinct fraction inputs, isolated preparation and comparison, status counts and batch scaling. The driver runs one fresh process per engine, with one initial pair and one full warm-up sweep per mode. Prepared-cache warmup uses the identical pair sequence. Internal upstream caches stay enabled. Math-Verify runs with upstream timeouts disabled because its Windows default failed on ordinary input. VeriMath's native limits remain enabled.

The serial comparison uses one Python loop and the same 32-entry reference LRU for every engine. The native batch uses its own bounded cache. MathHook uses parse, expand, simplify and is_zero. SymPy parses trusted, project-authored fixtures and compares expanded differences. A separate 64-entry cache measures repeated comparisons with both operands parsed. The pure-Python baselines strip the outer math delimiters only where required by their APIs.

Single-call latency uses perf_counter_ns, the sample median and nearest-rank p95 across 12 timed sweeps. Serial batches use nine measurements and native batches use fifteen. Peak working set covers the entire per-engine subprocess including imports. The separate tracemalloc pass covers Python-tracked allocations during one warm sweep and excludes Rust heap allocation counts. Cold measurements exclude interpreter startup. OS scheduling, clock frequency and background activity were uncontrolled. Results are descriptive measurements from one host.
