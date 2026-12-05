# VeriMath v0.2.0 release evaluation

The release evaluation uses the engine implementation at [revision `e8ec8ce`](https://github.com/hsreika/VeriMath/commit/e8ec8ce7bcbb9fa4771cd1e4e86c5c0544b97772). VeriMath v0.2.0 decided **225,973 of 456,559 generations (49.49%)**, up from **222,534 (48.74%)** in published v0.1.1. The full replay used all 225,129 question records, the same 20 checksummed shards and the existing OpenR1 grading protocol. No new rubric, variable inference or answer-key repair was applied. [v0.2.0 replay](openr1-v020-replay.json) · [Baseline replay](openr1-v011-replay.json) · [Pinned input manifest](../../openr1-v010-shards.json)

| Partition | Generations | v0.1.1 decisions | v0.2.0 match | v0.2.0 different | v0.2.0 review |
| --- | ---: | ---: | ---: | ---: | ---: |
| Development | 440,433 | 215,427 | 214,045 | 4,730 | 221,658 |
| Held out | 16,126 | 7,107 | 7,031 | 167 | 8,928 |
| Total | 456,559 | 222,534 | 221,076 | 4,897 | 230,586 |

The held-out partition contains 7,885 distinct normalized prompts on shard 18 absent from all other shards. Its partition fingerprint matches the baseline. The engine revision was fixed before held-out evaluation. [Partition and protocol](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/stable.md) · [Development history](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/v0.2.0.md)

## Changed verdicts and independent evidence

The row-by-row comparison found 3,440 new decisions and one previous match moved to review. No previous match became a difference or vice versa. The transition file also records changes between review reasons. A separate reader checks newly decided comparisons against their supplied keys. Independent readers confirmed all 3,440 new pairwise decisions against the stored answers, including all 91 newly decided held-out comparisons. The prior match moved to review was a correct fill-in. Family-level counts are available in the machine-readable report. General source-question accuracy cannot be estimated from those comparisons. [Transitions](openr1-v020-transitions.json) · [Independent checks](openr1-v020-review.json)

Of the 221,076 matches, 1,136 have a false upstream label. Of the 4,897 differences, 20 have a true upstream label. Those are label disagreements. They require independent question adjudication before being counted as false accepts or false rejects. Seven of 24 newly rejected boxes in the functions study solved the original question despite a different stored key. Previous development audits found incomplete keys and domain ambiguities. [Source-question audit](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/functions-milestone.md) · [Variable and notation gaps](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/notation-gaps.md) · [Named parameter review](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/named-systems.md)

## Throughput, tail latency and memory

Four clean worker processes per engine ran in alternating order on the same Windows host. Each worker warmed each workload, then timed three serial sweeps. The table shows the median across workers. Calls/s measures the time inside verification calls, excluding dataset input and JSON serialization. The completion workload used all 516 responses on every eighth question among the first 2,048 development rows of shard zero. The four-domain microbenchmark repeated four distinct examples.

| Workload | Version | Median µs | p95 µs | p99 µs | Calls/s |
| --- | --- | ---: | ---: | ---: | ---: |
| Scalar | 0.1.1 | 2.00 | 3.60 | 5.30 | 437,600 |
| Scalar | 0.2.0 | 1.80 | 4.10 | 5.25 | 443,799 |
| Four expanded domains | 0.1.1 | 0.40 | 0.60 | 0.80 | 2,533,936 |
| Four expanded domains | 0.2.0 | 2.35 | 4.45 | 5.85 | 386,865 |
| Complete responses | 0.1.1 | 11.15 | 33.40 | 43.65 | 80,650 |
| Complete responses | 0.2.0 | 11.25 | 33.75 | 46.75 | 77,120 |

On the complete-response sample, decisions increased from 263 to 267 per pass and measured throughput fell by 4.4%. End-of-process resident memory rose from 46.9 to 47.3 MiB. Both engines stopped on the same four resource-limited responses per pass. The older release immediately abstained on all four expanded-domain examples. VeriMath v0.2.0 performed actual comparisons on all four. Timing unsupported inputs measures a different operation. [Per-process outcomes, binary hashes and memory](v020-workloads.json)

## Competitor comparison

Nine warm serial batches repeated 16 fraction and polynomial pairs to make 128 ordered comparisons per batch. On this host median batch time was 0.292 ms for VeriMath v0.2.0, 87.965 ms for Math-Verify 0.9.0, 83.136 ms for MathHook 0.1.4 and 25.707 ms for the SymPy adapter using SymPy 1.14.0. The corresponding p95 values were 0.320, 92.445, 87.851 and 29.500 ms. See the raw report for per-domain decisions, initialization, RSS and budget controls. Across 32 distinct labelled pairs VeriMath v0.2.0 returned 32 correct decisions, with zero false accepts or false rejects, and abstained on one additional malformed input. Math-Verify returned 24 correct decisions, one false acceptance, six false rejections and one exception on the labelled pairs. It decided the unlabelled malformed input. MathHook and SymPy each returned 16 correct decisions on their narrower 16-pair comparison. The 352 VeriMath contract checks agreed with their fixtures. These timings describe this small warm workload. [v0.2.0 comparison](v020-comparison.json) · [v0.1.1 comparison on the same fixtures](v011-frozen-comparison.json) · [Historical competitor studies and fixture definitions](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/stable.md)

## Reproduce

Use the revision and SHA-256 values in the shard manifest. Install v0.1.1 into a separate Python environment with PyArrow and psutil. Install the v0.2.0 wheel matching the native binary digest in the report, PyArrow, psutil, SymPy, lark and mpmath into the evaluation environment. The replay scripts require Python 3.11 or later. For the exact published experiment, use a disposable checkout of the pinned source. These original commands expect the historical directory layout and write beside that checkout’s files. Replace the shard directory and baseline interpreter with local paths. The [current suite](../../README.md) writes new measurements to ignored output.

~~~sh
git clone https://github.com/hsreika/VeriMath.git verimath-v020-replay
cd verimath-v020-replay
git checkout --detach 43603f8f095f6f89624083c78cb4a98267036953
python benchmarks/openr1_full.py data --output benchmarks/openr1-v020-replay.json
python benchmarks/openr1_compare.py data --baseline-python PUBLIC_PYTHON --review development-changes.jsonl --output benchmarks/openr1-v020-transitions.json
python benchmarks/release_review.py development-changes.jsonl data PUBLIC_PYTHON --output benchmarks/openr1-v020-review.json
python benchmarks/release_workloads.py data PUBLIC_PYTHON benchmarks/v020-workloads.json
python benchmarks/run.py --engine verimath --engine math-verify --engine mathhook --engine sympy --engine fraction --engine texform --check-contract --rounds 7 --output comparison.json
~~~

The row-level development file is local research data. Retain the aggregate reports, partition fingerprint and per-shard verdict hashes for independent reproduction.
