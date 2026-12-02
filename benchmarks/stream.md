# Streaming Python grading

RC32’s `verify_iter` grades a file reader or other one-pass iterable with native workers. RC31's `verify_batch` takes a list and admits up to 4,096 pairs and 8 MiB per call. On the archived GSM8K model outputs, a generator was rejected as the wrong type, and the complete list of 5,276 pairs exceeded the row limit. The streaming API manages both limits for callers. [Python example](../docs/python.md#grading-a-stream-of-pairs)

## Results

All four methods returned identical ordered status, message, side, UTF-8 offset and witness fields for all 5,276 responses. Their results included 2,001 matches, 3,260 differences, eleven inconclusive answers and four parse failures. The [numeric comparison](gsm8k.md) checks these decisions separately against the archive labels and exact decimal arithmetic.

| Installed API and input handling | First verdict, median ms | Full file, median ms | Full file, p95 ms | Peak traced Python memory, MiB |
| --- | ---: | ---: | ---: | ---: |
| RC31 scalar, one pair at a time | 0.332 | 34.063 | 47.343 | 0.029 |
| RC31, load all pairs then grade in batches | 14.941 | 25.520 | 37.245 | 20.140 |
| RC31, manual batches from the reader | 0.744 | 26.109 | 36.107 | 0.150 |
| RC32, `verify_iter` from the reader | 0.836 | 33.090 | 47.745 | 0.149 |

The scalar loop delivered its first result fastest. Loading the file into a list before batching was fastest for the complete file, but delayed the first verdict and used more memory. The handwritten streaming baseline grouped 128 rows with `itertools.islice`. It works on this archive, where every group fits within the byte limit. RC32 also validates each pair, bounds batches containing long Unicode completions, and returns an operand diagnostic for an oversized row. All three batching methods used four native workers.

## Measurement and reproduction

The driver reads the [original GSM8K model archive](https://raw.githubusercontent.com/openai/grade-school-math/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data/example_model_solutions.jsonl) in question order, verifies its pinned SHA-256, and compares the four model outputs per question with the archived marked key. The benchmark used an AMD Ryzen 7 7840HS, Windows 11 x64, CPython 3.12.16, and optimized Rust wheels.

Each timing process checked the full verdict digest and ran one untimed sweep before eleven timed sweeps. Time includes opening the file, decoding JSON, constructing pairs, grading, consuming results and counting statuses. The verifier and its reference cache were reused. First-verdict timing ends when the first result becomes available. The p95 reported here is the slowest of eleven sweeps. Process startup and imports ran outside the timer.

Memory was measured separately in fresh processes using `tracemalloc` while consuming eight consecutive copies of the original file (42,208 rows). Results were discarded as they arrived. This measures peak traced Python allocations and omits native heap and process overhead. The raw file includes the samples, peaks in bytes and verdict digests. [Raw results](stream-results.json) · [Recorded terminal session](../examples/stream.cast)

Use the same CPython 3.11+ version for the driver and both wheel environments. Install the RC31 wheel into the baseline environment and RC32 into the candidate. [RC31 CI wheels](https://github.com/hsreika/VeriMath/actions/runs/46899094718) · [Driver](stream.py)

~~~sh
python benchmarks/stream.py path/to/example_model_solutions.jsonl --baseline-python path/to/rc31/python --candidate-python path/to/rc32/python --output results.json
~~~
