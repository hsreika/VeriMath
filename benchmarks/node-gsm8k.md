# Node.js and native Rust on GSM8K

Both builds returned identical ordered statuses, messages, diagnostic sides, UTF-8 offsets and witnesses on all 5,276 published GSM8K model responses. They graded 2,001 matches and 3,260 mismatches. Eleven submissions were inconclusive and four had parse failures. Every decided verdict agreed with the published correctness label. [Dataset and generation files](https://github.com/openai/grade-school-math/tree/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data) · [Input hashes, output digest and raw timings](node-gsm8k-results.json)

| Windows x64, single worker | Median elapsed | Responses/second |
| --- | ---: | ---: |
| Node.js 24.22.3, WebAssembly | 146.3 ms | 36,069 |
| Native Rust CLI, release build | 35.2 ms | 149,960 |

The harness starts a fresh process for each trial, pipes in the same JSON Lines bytes, and captures every output row. Timings include startup, input parsing, grading, serialization and output. Native and Node runs alternate order across seven timed trials after one warmup for each. The Node output also includes its nullable decision field, checked separately. The portable Wasm module measured 525,434 bytes. These are end-to-end times for this machine and workload. [Benchmark program](node_gsm8k.py) · [Terminal recording](../examples/node-grading.cast)

## Installable RC52 package

A fresh project installed the 184,248-byte RC52 Node archive offline and ran the example with a local JSONL file. A run on the full GSM8K archive compared all 5,276 ordered records, including each verdict, reason, location and witness, with the standalone Windows CLI. The results matched across the two interfaces. Node took 130.0 ms median and the CLI took 30.0 ms across seven fresh-process trials after warm-up. The grader accepted 2,001 responses, rejected 3,260 and left 15 ungraded. [Raw timings and hashes](rc52-node-gsm8k.json) · [Recorded install and file grading](../examples/node-file-grading.cast) · [Use the example in your project](../docs/node.md#grade-a-file-of-model-responses)

## RC59 from npm and crates.io

The `verimath` npm package and the CLI installed from crates.io returned identical verdicts and diagnostics on all 5,276 responses. Both accepted 2,001 responses and rejected 3,260. Eleven were inconclusive and four failed to parse. Across seven fresh-process runs on Windows x64, Node took 203.2 ms median and the Rust CLI took 48.7 ms. [Raw trials and hashes](rc59-npm-gsm8k.json) · [Recorded registry installs](https://raw.githubusercontent.com/hsreika/VeriMath/af7957141e70c56f194adc786136c43fec1b9bf8/examples/registry-install.mp4)

## Reproduce the benchmark

To reproduce, download the two pinned files `test.jsonl` and `example_model_solutions.jsonl` into one directory, follow the Node source build, and run the commands below. The harness verifies the source digests before grading. On Windows, use `target/release/verimath.exe`. [Node build instructions](../docs/node.md)

~~~sh
cargo build --locked --release -p verimath --bin verimath
python benchmarks/node_gsm8k.py /path/to/gsm8k target/release/verimath
~~~

To use an installed package in place of the local build, add `--module-dir path/to/node_modules/verimath` and pass the extracted CLI as the second positional argument. The driver copies the module and the example to an isolated project before timing either process.
