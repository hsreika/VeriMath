# End-to-end dataset grading

The RC10 standalone CLI graded **1,024 complete OpenR1 model answers in 62.59 ms** at the median. The installed Python command took 111.86 ms. A Python loop using the same VeriMath wheel, the same answer keys and the same fields took 246.58 ms. All three paths emitted identical ordered IDs, statuses, explanations, diagnostic locations and witnesses on every run. [Raw times, hashes and status counts](jsonl-results.json)

| File-to-file entry point | Median | p95 | Rows/s at median |
| --- | ---: | ---: | ---: |
| Standalone Rust executable | 62.59 ms | 108.17 ms | 16,360 |
| Installed `python -m verimath batch` | 111.86 ms | 347.16 ms | 9,154 |
| Python JSON Lines loop calling `Verifier.verify` | 246.58 ms | 403.39 ms | 4,153 |

The workload uses the first generation from each of the first 1,024 records of the first pinned OpenR1 `all/train` shard. Every row is included. The input occupies 15,222,691 bytes. The question and answer key identify 134 eligible single-choice questions. Other rows use the default math domain. The outcomes include 389 matches, eight mismatches, 105 inconclusive results, 30 parse failures, 487 unsupported expressions and five resource limits. All three processes completed the file and returned exit 2 for those five limits. Agreement checks pipeline consistency. Measuring mathematical accuracy on this sample would require independent answer labels. [Source shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Earlier independent choice evaluation](choices.md)

Each entry point started in a fresh process, read the same file, reused verifier policies and flushed one full JSON result per row to a regular file. Measurements include process startup, JSON handling, grading and writing. Generating the input and verifying the results took place outside the timed interval. After one warm-up per entry point, the harness rotated the starting order for 21 timed repetitions. The p95 is the 20th ordered time. The local filesystem cache was warm. These measurements come from one Windows 11 x64 machine with an AMD Ryzen 7 7840HS, CPython 3.12.16, PyArrow 26.0.1 and release builds using Rust 1.100.1. [Benchmark driver](jsonl.py)

## Diagnostic found during measurement

On row 958, the answer key used unsupported syntax and the completion exceeded Python's conversion limit. The native executable diagnosed the key. Python used to diagnose the candidate before asking Rust to parse the key. Python now checks the key when candidate conversion fails. A regression test exercises scalar and batch verification with oversized candidates and unpaired Unicode surrogates. Both interfaces still reject candidates that exceed their budget when the key is valid. [Python regression tests](../tests/test_python.py)

## Reproduce

Install the project from the same checkout as the native executable and download the shard linked above. The driver checks its full SHA-256 before use. On Windows, use `target/release/verimath.exe` as the native path.

~~~sh
python -m pip install . pyarrow==26.0.1
cargo build --release --locked --bin verimath
python benchmarks/jsonl.py train-00000-of-00020.parquet --native target/release/verimath --output local-results.json
~~~

The terminal recording runs the example file, the Python suite and a separate live repetition of the benchmark. From a checkout, use `asciinema play examples/batch.cast`. [Recording](../examples/batch.cast) · [CLI usage](../docs/cli.md)
