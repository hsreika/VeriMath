# Finding the source of an ungraded answer

RC14 can point a reviewer to the original text for 1,130 of 1,138 ungraded responses (99.3%) in a 2,048-row OpenR1 sample. RC13 located 834 (73.3%). Both versions made the same 910 grading decisions. The gain is in how many unresolved answers a reviewer can inspect. [Raw results](diagnostics-results.json) · [Driver](diagnostics.py) · [Example CLI session](../docs/cli.md#inspect-one-row)

## What the positions identify

We took the first 1,024 rows from each of two pinned OpenR1 all/train shards, used the full first generation and the supplied key, and enabled choice mode where the question supplied option labels. The resulting UTF-8 JSONL file was 30,199,529 bytes. The driver checked every ID, status, reason, side and witness against RC13. It checked every existing offset for equality and each new offset against the relevant construct in the original operand. [Dataset selection](jsonl.py) · [Shard revision and hashes](diagnostics-results.json)

| New source location | Responses |
| --- | ---: |
| Box in a choice response without a single final choice line | 102 |
| Last of multiple final boxes | 99 |
| First trailing text after a box | 53 |
| Start of an unfinished reasoning block | 26 |
| Box used as part of a larger expression | 5 |
| Exponent exceeding the coefficient bit limit | 5 |
| Unsupported irrational interval endpoint | 4 |
| Unsupported irrational relation operator | 1 |
| Qualified or rejected box | 1 |

Eight ungraded responses have no individual token to mark. Five compare a predicate with a scalar and three exceed the input-size limit. These counts describe the selected rows. They do not measure overall mathematical accuracy or time saved by a human reviewer.

## End-to-end time

| Command or comparison | Median | p95 |
| --- | ---: | ---: |
| Grade the complete file, RC13 | 174.40 ms | 202.15 ms |
| Grade the complete file, RC14 | 181.55 ms | 275.66 ms |
| Inspect line 1, RC14 CLI | 72.73 ms | 119.80 ms |
| Inspect line 1, Python helper | 102.76 ms | 144.20 ms |
| Inspect line 1,024, RC14 CLI | 84.99 ms | 108.63 ms |
| Inspect line 1,024, Python helper | 119.69 ms | 149.25 ms |
| Inspect line 2,031, RC14 CLI | 90.70 ms | 107.33 ms |
| Inspect line 2,031, Python helper | 137.10 ms | 174.54 ms |

Full-batch median latency rose 4.1% on this host. The row comparison uses two implementations that skip preceding rows, grade the selected row with the same RC14 engine and render identical output. The short Python helper assumes the known-valid benchmark file. The CLI handles malformed and oversized records. All times include starting a new process, reading the file and capturing output. Each command had one warm-up and 21 timed runs with rotating execution order. The p95 is the 20th ordered observation. Filesystem caches were warm. [Individual timing samples](diagnostics-results.json)

## Reproduce

The measured host ran Windows 11 on a Ryzen 7 7840HS with CPython 3.12.16. The baseline was the CI-built RC13 Windows wheel. The candidate was a local RC14 release build with Rust 1.100.1. Use a separate clean Python environment for each wheel and install PyArrow in the driver environment. Download the two pinned shards, then run the command below from the repository root. Supply the path to each environment's Python executable. [RC13 source](https://github.com/hsreika/VeriMath/tree/f67fdd44e755a9f7bc6cf4055b554ad4971909cc) · [RC14 wheels](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.14) · [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python benchmarks/diagnostics.py shard0.parquet shard1.parquet --baseline-python PATH_TO_RC13_PYTHON --candidate-python PATH_TO_RC14_PYTHON --output diagnostics-results.json
~~~

The recording replays the two inspection commands, a finite-set comparison, the Python test suite and an independent benchmark run. Both benchmark runs produced the same counts and source-location checks. The table above uses the first run. [Verification video](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.14/verimath-rc14-verification.mp4) · [Terminal recording](../examples/diagnostics.cast)
