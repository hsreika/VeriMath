# Grading intervals in the problem's variable

On two pinned OpenR1 shards the RC8 build graded all 102 qualifying model answers. All decisions agreed with an independent calculation of the sets using SymPy 1.14.0. RC7 graded 98 with the same agreement. Four references used a variable outside the RC7 grammar. One was `a ∈ (−∞,1]` paired with the final model answer `(0,1]`. Declaring `a` lets the grader reject that answer. For instance, zero satisfies the reference and lies outside the candidate.

| Full completions, generation zero | First shard | Second shard |
| --- | ---: | ---: |
| Dataset rows scanned | 11,257 | 11,257 |
| Natural interval matches / mismatches | 51 / 1 | 49 / 1 |
| RC7 correct / abstained | 49 / 3 | 49 / 1 |
| RC8 correct / abstained | 52 / 0 | 50 / 0 |
| One-point mismatch controls rejected, both versions | 52 / 52 | 50 / 50 |
| RC7 warm sweep median / p95 | 0.931 / 1.117 ms | 0.853 / 1.195 ms |
| RC8 warm sweep median / p95 | 0.984 / 1.127 ms | 0.868 / 1.214 ms |

The first shard supplied the examples that motivated the change. The second shard used the same selection rule after implementation. Its 50 pairs shared no row UUIDs with the first shard and added 34 new canonical set pairs, for 78 distinct set pairs overall. Only two natural pairs disagreed, so the generated endpoint errors are reported separately. With the default variable, all 64 verdict statuses in the broader stratified field sample matched RC7, including its 21 decisions. [Original sampling and results](rc7.md)

The selector reads explicit membership, half-open intervals and unions, requires a single recognizable final boxed answer, and keeps pairs for which it can build both exact sets. The model's full completion is passed to the grader. For RC8, the driver reads the variable from the reference's membership prefix and reuses a verifier for that letter. An unnamed reference uses `x`. The first shard's sweep contains 104 pairs including controls and the second has 100. Each timing includes Python dispatch and verdict retrieval after verifier selection. Each wheel ran one warm-up and 21 measured sweeps. The p95 is the 20th ordered observation. Measurements used a Ryzen 7 7840HS on Windows 11 x64, CPython 3.12.16 and the default Cargo release profile. [First-shard records and timings](openr1-named-intervals-shard0.json) · [Second-shard records and timings](openr1-named-intervals-shard1.json)

The local wheel passed 46 Python tests and 26 executable documentation examples. The Rust suite passed 10 tests, including all 83 contract fixtures and a pass across every supported variable name. The terminal recording runs the installed CLI, the Python suite and a timed single comparison. [Watch the verification run](https://raw.githubusercontent.com/hsreika/VeriMath/af7957141e70c56f194adc786136c43fec1b9bf8/examples/named-variables.mp4)

Build and install the candidate wheel from this checkout and install SymPy 1.14.0 and PyArrow 26.0.1 alongside it. Install the public RC7 wheel in a second environment. The runner verifies the contents of each shard before reading it. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python benchmarks/openr1_intervals.py train-00000-of-00020.parquet --shard-index 0 --reference-variables --baseline-python path/to/rc7/python --output shard0.json
python benchmarks/openr1_intervals.py train-00001-of-00020.parquet --shard-index 1 --reference-variables --baseline-python path/to/rc7/python --output shard1.json
~~~
