# Benchmark record · RC2 · 2 December 2026

On one Windows 11 machine (AMD Ryzen 7 7840HS, 8 cores / 16 logical CPUs), VeriMath processed the 128-pair serial batch in **0.318 ms**. Math-Verify 0.9.0 took **75.595 ms**. Both returned the expected verdict on every distinct scalar pair. The batch consists of eight repetitions of 16 small, manually labelled pairs.

| Python entry point | Fraction median, µs | Polynomial median / p95, µs | Both operands cached, median µs | Serial 128-pair median, ms | Peak working set, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| VeriMath RC2 | 2.10 | 3.80 / 5.40 | 0.40 | 0.318 | 28.24 |
| Math-Verify 0.9.0 | 786.15 | 2,963.50 / 5,488.80 | 20.80 | 75.595 | 71.67 |
| Math-Verify main ba3d3aa | 769.70 | 3,072.70 / 5,903.60 | 21.80 | 76.736 | 71.12 |
| Math-Verify PR #92 eb44afc | 783.95 | 3,021.85 / 5,948.70 | 30.30 | 81.884 | 71.14 |
| MathHook 0.1.4 | 632.65 | 646.60 / 929.80 | 2.80 | 88.158 | 30.88 |
| SymPy 1.14.0 | 175.45 | 196.90 / 241.40 | 2.50 | 24.013 | 61.27 |
| Python Fraction, rational literals only | 1.80 | — | 0.40 | — | 27.03 |

The first two timing columns use a bounded reference cache. The both-cached column uses the common scalar subset for each engine and a cache for both normalized operands. Fraction sees only literal fractions. A dedicated integer check with Python int took 0.20 µs against VeriMath's 1.80 µs.

The first fraction pair after initialization took 44.3 µs in VeriMath and 51.3 ms in Math-Verify. Warm reference preparation on that pair took 1.5 and 59.9 µs respectively. TeXForm 0.12.0 parsed the scalar fixture strings into documents in a median 1.6 µs. That measurement excludes mathematical comparison.

On the same 128-pair workload the four-worker native batch, including conversion of results back to Python booleans, took 0.122 ms. On 1,024-pair batches the 1, 2, 4 and 8 worker configurations produced 0.44, 0.78, 1.37, 1.81 million pairs per second respectively. Those scaling figures include materializing Python result objects.

## Correctness and coverage

Six absolute-value pairs test open and closed intervals, a shifted and scaled argument, a signed right-hand side, disjoint rays and equality of magnitudes. VeriMath returned all six expected verdicts, with a median of **3.05 µs** and p95 of 3.40 µs. Math-Verify 0.9.0 returned four false negatives and two correct verdicts, with a median of **930.95 µs** and p95 of 15,369.30 µs. Its main and PR snapshots produced the same verdicts. Each pair ran 12 times with reference caching for these timings.

The four ordinary relation fixtures distinguish an open endpoint, a reversed chain, a redundant true link and true versus false constant equations. VeriMath decided all four correctly. Math-Verify returned one correct verdict, one false positive, one false negative and one exception. Both engines passed the 16 shared scalar fixtures. The malformed candidate produced an ungraded VeriMath result. Repetitions of a fixture do not constitute independent correctness evidence.

The 74-row [contract corpus](../fixtures/contract.json) contains 34 equivalences, eleven differences, seven inconclusive cases, fourteen unsupported inputs, seven parse failures and one resource limit. Differential tests independently partition affine branches at kinks and intersections using exact rational arithmetic. Positive scaling and reversal provide additional known-equivalent chains.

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
