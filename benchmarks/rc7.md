# VeriMath 0.1.0rc7 measurements

RC7 compared full model completions containing interval answers against their references. It decided 49 of 52 qualifying pairs and agreed with the independent set calculation on all 49. RC6 abstained on all 52. The sole naturally different pair was among RC7's three abstentions.

## Field selection and results

We scanned generation zero of all 11,257 rows in the first pinned OpenR1 **all/train** shard. A separate recognizer selected pairs with an explicit membership statement, a union, or a half-open interval on each side, and a single terminal boxed candidate. It read rational endpoints independently of VeriMath and constructed SymPy sets. We retained every qualifying row, including repeated mathematical examples. The 52 pairs represented 44 distinct pairs of canonical sets. Labels compare the submitted sets against the dataset references. They do not certify the original problem solutions. [Selection and replay code](openr1_intervals.py) · [Inputs, hashes, witnesses and per-row outcomes](openr1-interval-results.json)

| Workload | Pairs | RC6 decisions | RC7 decisions |
| --- | ---: | ---: | ---: |
| Naturally equal sets | 51 | 0 | 49 equivalent |
| Naturally different sets | 1 | 0 | 0 |
| Generated references differing at exactly one point | 52 | 0 | 52 different |

All three natural abstentions had a reference using a variable other than `x`. For the generated controls, the original completion stayed intact. The driver changed a finite boundary's inclusion in its reference, or used zero for a set with no boundary. SymPy checked that the symmetric difference was exactly the recorded singleton. These controls test open and closed endpoint errors. They do not estimate the frequency of incorrect model answers.

In the separate 64-row stratified OpenR1 **default/train** sample, decisions rose from 20 to 21. The new decision was row 78, a union with decimal endpoints and different separator conventions. It agreed with the prior review. The other 63 verdict statuses stayed the same. [Reviewed replay](openr1-reviewed-rc7.json) · [Original labels](openr1-review.json)

## Performance

A warm sweep covering the 52 real pairs and their 52 controls took **1.072 ms median** and **1.318 ms p95** through RC7's serial Python API. RC6 took 0.043 ms median while abstaining on every input. Both measured 21 sweeps after one warm-up and checked verdict stability after each sweep.

On the established 128-pair fraction and polynomial batch, RC7 took **0.337 ms** through the serial API and **0.136 ms** through the four-worker native batch. Math-Verify 0.9.0 took **114.796 ms** through its serial API. For literal integers, Python's built-in comparison took 0.2 µs median against VeriMath's 1.8 µs. These figures come from one Windows 11 x64 host with a Ryzen 7 7840HS, CPython 3.12.16, rustc 1.100.1 and Cargo release optimization. [Raw comparative data](results-rc7.json) · [Warm-ups, workloads and upstream versions](README.md#reproduce)

## Tests and reproduction

The local Rust suite passed nine tests, including all 83 contract fixtures. The installed wheel passed 42 Python tests, including 350 generated union comparisons against SymPy and 180 absolute-value relations checked against independently constructed intervals and their near misses. Both CLI launchers, prepared comparisons, ambiguity, resource limits and paired TeX delimiters are covered. The Python reference passed 22 doctests. A Windows AddressSanitizer fuzz smoke completed 35,000 inputs with seed 47 and a maximum length of 2,048 bytes.

Install RC7, SymPy 1.14.0 and PyArrow 26.0.1 in an environment. Install RC6 into a separate environment. Download the [pinned Parquet shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet). The driver checks its SHA-256 before reading any rows. The baseline interpreter only needs the RC6 wheel.

~~~sh
python benchmarks/openr1_intervals.py path/to/train-00000-of-00020.parquet --baseline-python path/to/rc6/python --output interval-results.json
python benchmarks/review_openr1.py
python -m pytest -q tests
python -X utf8 -m doctest docs/python.md
cargo test --workspace --locked
~~~

To repeat the comparative timings, use the [benchmark setup](README.md#reproduce) and pass `--output results-rc7.json` to `benchmarks/run.py`. The release includes the measured limitations and the full row-level records so other workloads can be compared against this one.
