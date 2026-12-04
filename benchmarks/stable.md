# VeriMath v0.1.0 benchmark baseline

The measurements below use v0.1.0. For v0.1.1 we reran the full OpenR1 evaluation. Each of the 20 shard verdict hashes and both partition summaries matched the baseline. The ten boxed-factor controls exercise the extraction change directly. The separate stable Polars replay reproduced the nine AQuA key conflicts. [v0.1.1 shard hashes and partition totals](openr1-v011-replay.json) · [Patch controls](extraction.md#when-a-box-marks-only-one-factor) · [Polars results](choice-key-review.md)

## OpenR1, all questions and generations

The canonical `all/train` split contains **225,129 question rows and 456,559 generations**. The v0.1.0 engine decided 222,534 of them (48.74%). It returned 217,738 matches, 4,796 differences and 234,025 abstentions. Resource limits accounted for 1,150 abstentions. A match measures agreement with the supplied key under the configured rules. [Dataset card](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68) · [Per-shard hashes and complete result](openr1-v010-baseline.json)

| Partition | Question rows | Generations | Match | Different | Ungraded |
| --- | ---: | ---: | ---: | ---: | ---: |
| Development | 217,148 | 440,433 | 210,791 | 4,636 | 225,006 |
| Held out | 7,981 | 16,126 | 6,947 | 160 | 9,019 |

We reserved shard 18 before reading its generations. Prompts that also appear in any other shard stay in development. Unicode normalization and whitespace folding group exact normalized duplicates. The 7,885 distinct held-out prompts stay out of example selection and improvement prioritization. Paraphrases can cross the boundary. The report publishes aggregate diagnostics and the split fingerprint. It retains upstream Math-Verify labels in a separate agreement table. For example, development contains 972 VeriMath matches labelled false upstream and 20 differences labelled true. Those disagreements require mathematical adjudication before use as false acceptance or rejection counts.

### Where coverage could improve

On development data the largest abstention group was an unknown variable, function or command in the **key** (89,431 responses). Review a blinded sample to separate named variables, unsupported functions and genuine key ambiguity before extending the grammar. Another 28,681 submissions lacked an unambiguous final choice and 26,216 contained multiple final boxes. More permissive extraction could award credit for discarded alternatives. Evaluate proposed changes against independent near misses and preserve the held-out partition. The next interpretation-sensitive group is the 14,945 keys with an ambiguous pair or list. A trusted question rubric can distinguish intervals and ordered tuples.

A follow-up reviewed 64 distinct prompts from this group and tested automatic variable declarations on 19 development shards. The policy would add 4,525 decisions. Separate controlled submissions exposed false credit for an incomplete answer and rejection of a valid period. Three individually reviewed unit rules recovered six correct natural responses. [Reference audit, worked examples and reproduction commands](openr1-reference-audit.md)

### Reproduce the full pass

Use Python 3.11+ with the source checkout installed and PyArrow. Download `all/train-*.parquet` at the pinned revision, then pass the directory containing the 20 files. The driver verifies every shard's SHA-256, processes generations in source order, and hashes the structured verdicts. Its bandwidth and memory use do not depend on materializing all completions at once. [Dataset file manifest](openr1-v010-shards.json) · [Evaluation program](openr1_full.py)

~~~sh
hf download open-r1/OpenR1-Math-220k --repo-type dataset --revision e4e141ec9dea9f8326f4d347be56105859b2bd68 --include 'all/train-*.parquet' --local-dir data/openr1
python benchmarks/openr1_full.py data/openr1/all --output openr1-local.json
~~~

## Competitive measurements

The common serial workload repeats 16 labelled fraction and polynomial pairs eight times. All four engines in this table decided all 16 correctly. Times include parsing and comparison across the Python boundary with a bounded reference cache. Throughput uses 128 pairs divided by median batch elapsed time. Peak memory is the maximum working set of each isolated benchmark process, including imports. [Raw timing samples, versions, fixture digest and methodology](v010-comparison.json) · [Benchmark implementation](run.py)

| Engine | Batch median | Batch p95 | Pairs/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: |
| VeriMath 0.1.0 | 0.322 ms | 0.359 ms | 397,639 | 29.52 |
| Math-Verify 0.9.0 | 140.789 ms | 144.066 ms | 909 | 72.52 |
| MathHook 0.1.4 | 94.413 ms | 101.978 ms | 1,356 | 31.96 |
| SymPy 1.14.0 | 32.530 ms | 37.409 ms | 3,935 | 62.51 |

Across the broader 32 labelled fixtures, VeriMath decided all 32 correctly and abstained on a separate malformed case. Math-Verify returned 24 correct decisions, one false acceptance, six false rejections and one comparison exception on the 32. It returned a decision on the unlabelled malformed case. MathHook and SymPy were evaluated only on their 16 shared scalar cases. On eight fraction fixtures Python's standard-library Fraction also gave the correct answers and had lower warm p95 latency (3.4 µs versus 3.9 µs). The 297 VeriMath-specific contract, extraction and rubric checks matched their expected decision or abstention. These samples exercise specific behavior and cannot establish population error rates.

Measurements used Windows 11 x64, a Ryzen 7 7840HS, CPython 3.12.16 and Rust 1.100.1. The results include nine batch trials, twelve scalar sweeps, cold and warm paths, and separate cache configurations. Upstream timeouts were disabled for these Windows measurements. Use a separate process for time-bounded external evaluations. [Exact dependencies](requirements.txt) · [Reproduction protocol](README.md#reproduce)

On the 5,276 archived GSM8K model responses, VeriMath and Math-Verify with the numeric extraction protocol each returned 5,261 decisions agreeing with the labels, zero false accepts or rejects on decided rows, and 15 abstentions. The source dataset rule agreed with every stored label, including the rows it scores as wrong for missing or malformed responses. On a fixed 480-response timing subset, medians were 1.09 ms for scalar VeriMath, 0.46 ms using its four-worker batch, 204.29 ms for numeric Math-Verify and 0.25 ms for the source rule. [GSM8K versions, source digests and measurements](v010-gsm8k.json) · [Reproduction steps and limitations](gsm8k.md)

~~~sh
python -m pip install -r benchmarks/requirements.txt
maturin develop --release --locked
python benchmarks/run.py --rounds 12 --check-contract --output local-comparison.json
~~~
