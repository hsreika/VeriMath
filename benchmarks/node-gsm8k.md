# Node.js and native Rust on GSM8K

Both builds returned identical ordered statuses, messages, diagnostic sides, UTF-8 offsets and witnesses on all 5,276 published GSM8K model responses. They graded 2,001 matches and 3,260 mismatches. Eleven submissions were inconclusive and four had parse failures. Every decided verdict agreed with the published correctness label. [Dataset and generation files](https://github.com/openai/grade-school-math/tree/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data) · [Input hashes, output digest and raw timings](node-gsm8k-results.json)

| Windows x64, single worker | Median elapsed | Responses/second |
| --- | ---: | ---: |
| Node.js 24.22.3, WebAssembly | 146.3 ms | 36,069 |
| Native Rust CLI, release build | 35.2 ms | 149,960 |

The harness starts a fresh process for each trial, pipes in the same JSON Lines bytes, and captures every output row. Timings include startup, input parsing, grading, serialization and output. Native and Node runs alternate order across seven timed trials after one warmup for each. The Node output also includes its nullable decision field, checked separately. The portable Wasm module measured 525,434 bytes. These are end-to-end times for this machine and workload. [Benchmark program](node_gsm8k.py) · [Terminal recording](../examples/node-grading.cast)

To reproduce, download the two pinned files `test.jsonl` and `example_model_solutions.jsonl` into one directory, follow the Node source build, and run the commands below. The harness verifies the source digests before grading. On Windows, use `target/release/verimath.exe`. [Node build instructions](../docs/node.md)

~~~sh
cargo build --locked --release -p verimath --bin verimath
python benchmarks/node_gsm8k.py /path/to/gsm8k target/release/verimath
~~~
