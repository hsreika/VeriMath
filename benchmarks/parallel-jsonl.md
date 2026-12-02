# Parallel JSONL grading

The RC29 wheel graded an 11,257-row OpenR1 shard in **381 ms with four workers**, compared with **693 ms** for the public RC28 wheel on Windows. Across three full shards, all **33,770** ordered verdicts, all three review reports and all exit codes matched RC28 at every tested worker count. [Raw measurements and digests](parallel-jsonl-results.json) · [CLI guide](../docs/cli.md#grading-with-multiple-workers) · [Terminal recording](../examples/parallel-jsonl.cast)

| Installed CLI on the 160.55 MB shard | Median | p95 | Rows/s at median | Sampled peak RSS |
| --- | ---: | ---: | ---: | ---: |
| RC28 | 693.45 ms | 731.03 ms | 16,233 | 14.4 MiB |
| RC29 default, one worker | 692.01 ms | 714.11 ms | 16,267 | 14.2 MiB |
| RC29, 2 workers | 462.13 ms | 505.43 ms | 24,359 | 16.2 MiB |
| RC29, 4 workers | 380.56 ms | 424.43 ms | 29,580 | 19.1 MiB |
| RC29, 8 workers | 335.85 ms | 372.38 ms | 33,518 | 23.8 MiB |
| RC29, 16 workers | 332.72 ms | 370.78 ms | 33,833 | 31.6 MiB |

The last eight workers saved about **3 ms** at the median and added **7.8 MiB** of sampled resident memory. Small files showed little separation. The four-row quick start took 76.21 ms for RC28, 72.96 ms for RC29 at the default, and 70.84 ms with four workers. Those times include Python startup.

## Hosted runners

Both runners reproduced the Windows verdict and review hashes for all three shards at every worker count. The table shows median elapsed time for the 11,257-row shard. Each host used clean RC28 and RC29 environments with the same interpreter on that host. [Hosted run](https://github.com/hsreika/VeriMath/actions/runs/46888098000) · [Raw samples, p95 and memory measurements](parallel-jsonl-hosted.json)

| Runner | RC28 | RC29 default | 2 workers | 4 workers | 8 workers | 16 workers |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Linux x64, AMD EPYC 9V45, 4 logical CPUs | 314.35 ms | 314.31 ms | 214.16 ms | **164.14 ms** | 214.33 ms | 214.42 ms |
| macOS ARM64, virtual Apple M1, 3 logical CPUs | 472.87 ms | 463.93 ms | 369.62 ms | 366.92 ms | 335.12 ms | **323.02 ms** |

Four workers delivered 1.92× the RC28 throughput on Linux and 1.29× on macOS. Increasing the worker count beyond four cost about 50 ms on the Linux runner. The four-row demo took 15.53 ms at the RC29 default and 15.56 ms with four workers on Linux. On macOS it took 33.46 ms and 33.51 ms respectively. These measurements describe the two virtual machines during this run.

## What changed

An instrumented RC28 native build on the first shard spent about 116 ms reading physical records, 31 ms validating UTF-8 and 261 ms decoding JSON. Mathematical grading took 159 ms. The implementation now lets a caller decode and grade complete records concurrently within one bounded read. Physical line numbers still determine verdict order and review examples. The CLI tests exercise split UTF-8 characters, a 1 MiB record, oversized rows, invalid JSON, duplicate IDs, a final line without LF and a producer that waits for output before sending the remainder of its input. [Regression tests](../tests/test_cli.py)

## Reproduce

Use the RC28 OpenR1 importer to export generation zero from complete shards 0, 1 and 19. The script checks each input against its recorded SHA-256 and checks the public baseline against the previous field evaluation. It runs the same file-to-file command with completion extraction and review enabled for every comparison. [Pinned shard downloads](openr1-import.md#reproduce) · [Shard 19](openr1-import.md#held-out-shard) · [Baseline verdicts](markdown-answers-results.json)

Install the public RC28 wheel and a release build of RC29 in separate clean environments using the same CPython interpreter. The driver uses Python 3.11+ and psutil. The three input paths below are the exported JSONL files in shard order. A manual GitHub Actions workflow prepares the exports and runs this benchmark on Linux x64 and Apple Silicon. It saves the JSON measurements and host details for each runner. [Driver](parallel_jsonl.py) · [Hosted workflow](https://github.com/hsreika/VeriMath/actions/workflows/benchmark-jsonl.yml)

~~~sh
python -m verimath.openr1 train-00000-of-00020.parquet -o shard0.jsonl
python -m verimath.openr1 train-00001-of-00020.parquet -o shard1.jsonl
python -m verimath.openr1 train-00019-of-00020.parquet -o shard19.jsonl
python benchmarks/parallel_jsonl.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC28_PYTHON --candidate-python PATH_TO_RC29_PYTHON --output local-results.json
~~~

The Windows run used an AMD Ryzen 7 7840HS (8 cores, 16 hardware threads), Windows 11 x64, CPython 3.12.16, Rust 1.100.1 and psutil 7.2.2. A warm-up per configuration preceded 11 timed runs with rotating start order. Each run started a new process, read the local file and wrote the verdicts and summary. The nearest-rank p95 is the maximum of 11 measurements. The input remained in the filesystem cache. Output checks, dataset preparation and RSS measurement were outside the timers. Memory was sampled in a separate run at approximately 5 ms intervals, using the largest individual RSS among the launched process and its descendants to include the actual interpreter behind a Windows environment launcher. Sampling can miss short-lived peaks.
