# Grading complete OpenR1 shards

The RC27 importer produced **856 additional decisions** on the first 22,514 responses of the pinned OpenR1 `all/train` split. Coverage rose from **10,006 to 10,862 decisions** (44.4% to 48.2%). The historical RC26 benchmark accepted bare multiple-choice keys. The importer also recognizes keys such as `\text{C}` when the original question declares the option list. Both pipelines used the same generation and original key throughout. [Raw results](openr1-import-results.json) · [Importer guide](../docs/openr1.md) · [Terminal recording](../examples/openr1-import.cast)

| Outcome | Shard 0 | Shard 1 | Total |
| --- | ---: | ---: | ---: |
| Source rows | 11,257 | 11,257 | 22,514 |
| Newly recognized choice questions | 634 | 578 | 1,212 |
| Additional matching decisions | 451 | 391 | 842 |
| Additional differing decisions | 8 | 6 | 14 |
| Recognized choice questions still ungraded among those additions | 175 | 181 | 356 |

For each new choice row, a second prompt parser confirmed the alphabet once given the unwrapped key. A separate reader of the submitted text agreed with all 856 new decisions. Substituting a different option for each of the 856 readable submissions produced 856 rejections. In the other 21,302 rows, the entire verdict, diagnostic, ID and physical line agreed between pipelines. The driver also checked every original key, selected generation and UUID, including a null UUID. Both pipelines reported the same 59 resource-limit outcomes and zero invalid records. [Reproduction driver](openr1_import.py) · [Existing choice-label benchmark](choices.md)

Label agreement measures what the model selected. The dataset key itself can warrant review. On shard 0, line 1033, a line parallel to a plane cannot intersect a line contained in that plane. The two lines can be parallel or skew, so option C fits and the submission D differs. On shard 1, line 509, options A and B display the same strict inequality, with a stray quotation mark in B. The label difference is genuine, but treating it as a mathematical error would need a corrected question. The raw results identify all 14 differing rows.

Of the 356 remaining abstentions, the independent reader could identify a terminal letter on 349. For example, shard 0 line 59 ends with a boxed B embedded in a sentence giving the value of a variable. The grader requires a clear final choice declaration there. The remaining seven also lacked a readable label under the independent rule. These results apply to the first generation of two consecutive shards.

## Held-out shard

After freezing the importer, we replayed all 11,256 rows from the final shard of the same dataset revision. The importer newly recognized 611 choice questions and decided 390 of them. An independent label reader agreed with all 383 matches and seven differences. All 390 rotated-key controls were rejected. Two questions returned to math mode, including one previous match. Decision coverage rose from **5,037 to 5,426**, a net gain of 389. Both runs recorded 35 resource-limit outcomes. [Raw held-out results](openr1-import-holdout.json) · [Held-out shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00019-of-00020.parquet)

We inspected the three rows where the option readers differed. On line 3472 the old reader truncated a seven-day list at F. Both versions abstained. Line 8668 labels four expressions A–D and then lists four answer combinations A–D. The candidate abstained on this previously matching row because there are two complete lists. On line 10206 the question gives four numeric options inline and repeats their identifiers in an explicit A–D list. The candidate used that list. The older reader returned no alphabet. These cases show where formatting can change the grading mode.

## File-to-file timing

| Stage on the first 1,024 rows of shard 0 | Median | p95 |
| --- | ---: | ---: |
| Parquet to 15.26 MB UTF-8 JSONL | 533.74 ms | 564.78 ms |
| JSONL to an ordered verdict file | 470.87 ms | 514.59 ms |
| Both commands end to end | 1,017.17 ms | 1,059.91 ms |

The complete workflow processed **1,007 rows per second** at the median on Windows 11 x64, AMD Ryzen 7 7840HS, CPython 3.12.16, PyArrow 26.0.1 and a Rust 1.100.1 release build. Each command ran in a fresh process. Times include loading dependencies, reading local data and writing the output files. One warm-up preceded 11 measured runs on a warm filesystem. The nearest-rank p95 is the slowest of the 11 observations. Each repeat produced the same input and verdict hashes. Full-shard validation and hashing ran outside the timers.

## Reproduce

Download the two Parquet shards and install the RC26 wheel in a separate environment. Run the benchmark from the RC27 checkout with Python 3.11+ and the optional PyArrow dependency. The earlier preparation script verifies both shard digests before the comparison. The JSON report contains the source revision, hashes, per-shard statuses, example lines and raw nanosecond measurements. [RC26 wheels](https://github.com/hsreika/VeriMath/actions/runs/46873581815) · [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install . pyarrow==26.0.1
python benchmarks/openr1_import.py shard0.parquet shard1.parquet --baseline-python PATH_TO_RC26_PYTHON --output local-openr1.json
python benchmarks/openr1_import.py --holdout shard19.parquet --baseline-python PATH_TO_RC26_PYTHON --output local-holdout.json
~~~

## All generations

The RC54 importer exported 68,505 responses from 33,770 questions across shards 0, 1 and 19. The old default exported 33,770 responses. For each source question, we checked that the first exported record (apart from its new source position) and the first verdict, including diagnostics, agreed with RC53. For every later response we checked its full text, UUID, key, choice rubric, source row, generation and output order. [Importer guide](../docs/openr1.md#grade-every-response-to-a-question) · [Recorded CLI example](../examples/openr1-generations.cast)

| Shard | Questions | Responses | First response differed or was ungraded, later response matched | First response matched, later response differed or was ungraded |
| --- | ---: | ---: | ---: | ---: |
| 0 | 11,257 | 22,809 | 582 | 600 |
| 1 | 11,257 | 22,826 | 578 | 597 |
| 19 | 11,256 | 22,870 | 600 | 569 |
| **Total** | **33,770** | **68,505** | **1,760** | **1,766** |

A match here means agreement with the stored key under VeriMath’s completion rules. Questions had between one and six generations. Restricting the evaluation to the first generation conceals both later matches and later attempts that need review or differ from the key. The counts describe these three shards.

On the first 512 two-response questions from shard 0, exporting all 1,024 responses took **342 ms** median in one RC54 invocation. Exporting the same responses using two RC53 invocations took **841 ms** median. We checked the two files against the single export after each run. The two-invocation timing excludes combining its files. Both timings include process startup, Parquet reads and JSONL writes. Grading ran separately. The Windows 11 x64 host used a Ryzen 7 7840HS, CPython 3.12.16 and PyArrow 26.0.1. We warmed both workflows once and alternated their order over seven measured trials on the local filesystem. [Raw measurements, hashes and verdict counts](openr1-generations-results.json)

To reproduce the replay, use two Python environments with PyArrow 26.0.1, one with VeriMath RC53 and one with RC54. Run from the RC54 checkout using its environment. Supply the three pinned Parquet shards in order. The driver checks their SHA-256 digests before grading. [Dataset revision](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68/all) · [Benchmark driver](openr1_generations.py)

~~~sh
python benchmarks/openr1_generations.py shard0.parquet shard1.parquet shard19.parquet --baseline-python PATH_TO_RC53_PYTHON --output results.json
~~~
