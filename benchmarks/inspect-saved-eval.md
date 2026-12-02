# Rescoring an Inspect AI log

On Windows x64 with CPython 3.12.16, VeriMath RC21 and the built-in Inspect AI 0.3.294 math scorer both agreed with all **24 reviewed OpenR1 answer pairs**. Each awarded credit to 12 responses. VeriMath took **97.08 ms median** to rescore the in-memory log, compared with **285.00 ms** for Inspect's math scorer.

| Scorer | Agreements with review | Scored / total | Model accuracy on scored answers | Median per 24 |
| --- | ---: | ---: | ---: | ---: |
| VeriMath | 24 | 24 / 24 | 50% | 97.08 ms |
| Inspect math | 24 | 24 / 24 | 50% | 285.00 ms |

The existing manifest selects 12 matches and 12 mismatches whose generation ends in a boxed integer. The driver checks the source shard and every selected reference/completion pair against their recorded hashes. It replays each original completion in full. Five multi-part or ambiguous questions had already been withheld during the original review. The balanced selection measures agreement and speed within this answer format. Estimating natural model accuracy or grader coverage requires a representative sample. [Selection and review](rc6.md#real-boxed-integer-answers) · [Reviewed manifest](openr1-integers.json)

The driver writes one Inspect evaluation and reads it back. Both scorers receive the same log, the same accuracy metric and one warm-up. Nine timed passes per scorer alternate execution order. Each pass includes Inspect's log copy, scorer dispatch and metric aggregation. Initial imports, loading the parquet file, model inference and disk I/O are outside the timed interval. The driver checks sample IDs and agreement counts after every pass. [All timing samples and versions](inspect-saved-eval.json) · [Driver](inspect_saved_eval.py)

## Reproduce

From the RC21 checkout with Python 3.11 or later, install the optional scorer and benchmark dependencies. Supply the first `all/train` shard from the pinned OpenR1 revision. The benchmark checks its SHA-256 before reading the reviewed questions. [Pinned OpenR1 shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/blob/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet)

~~~sh
python -m pip install ".[inspect]" "inspect-ai[math]==0.3.294" "pyarrow==26.0.1"
python benchmarks/inspect_saved_eval.py train-00000-of-00020.parquet inspect-logs --output timings.json
~~~

A separate three-response recording shows one match, one difference and one unscored expression. The CLI writes a second log and preserves the original. The integration tests also exercise an invalid answer key and an input limit. [Terminal recording](../examples/inspect-saved-log.cast) · [Offline tutorial](../docs/inspect.md)
