# Grading coordinates, finite sets and intervals

A question about a point and one about an interval can both have the answer `(0,1)`. RC13 lets callers supply that meaning. We checked the effect on complete answers from OpenR1 and on controlled differences that change exactly what a grader needs to notice. [API examples](../docs/python.md#declaring-the-answer-type) · [Row-level results and timings](answer-types-results.json)

## Field results

The driver took the first nine eligible references of each type from each of two pinned OpenR1 all/train shards. Screening used the problem's wording and a restricted rational reference grammar. We then reviewed all 54 questions before grading the completions. We excluded 14 multipart questions, one question asking for a family of sets and one asking for three named primes. We retained both original generations for all 38 remaining questions. The two shards contain some repeated problems. These are 76 answer comparisons on a selected population. [Review, IDs and exclusions](answer-types-review.json) · [Selection and scoring code](answer_types.py)

We read the submitted final values against the dataset keys before measuring the engines. Seventy-five agreed. One generation included zero in a decreasing interval while the supplied key excluded zero. Including the stationary endpoint is mathematically defensible for the original function. A mismatch here denotes disagreement with the key. The review judges the final answer alone. A second independent reviewer has yet to assess these labels.

| Engine and policy | Key matches accepted / 75 | Key differences detected / 1 | Ungraded / 76 | Median per 76 | p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| VeriMath RC12, default math domain | 0 | 0 | 76 | 0.048 ms | 0.101 ms |
| VeriMath RC13, default math domain | 0 | 0 | 76 | 0.064 ms | 0.130 ms |
| VeriMath RC13, declared types | 69 | 1 | 6 | 0.620 ms | 1.016 ms |
| Math-Verify 0.9.0 | 75 | 1 | 0 | 689.914 ms | 772.083 ms |

Math-Verify graded six more answers. Three responses boxed a scalar for a singleton set. Two described the range for which a proposition was false, which triggered VeriMath's rejection-phrase check. One put the boxed answer on the right of an equality in a larger math span. The default math policy declined all 76 ambiguous references. On the separate 2,048-row RC12 field workload, every full JSON verdict in default mode stayed identical, including all 910 mathematical decisions. [Previous field workload](extraction.md)

We also replayed 128 existing fraction and polynomial pairs with 201 sweeps per mode across eight alternating process pairs. The median of the serial medians was 0.409 ms for RC12 and 0.413 ms for RC13. With four native workers, it was 0.163 ms and 0.162 ms respectively. These small differences are specific to this run. [Paired measurements](answer-types-scalar-baseline.json) · [Scalar control driver](scalar_control.py)

## Wrong submissions

For each of the 38 questions we reassigned the first full response from a different question of the same type with an independently different key. Separate controls reversed tuple coordinates, added a missing integer to a finite set, or toggled inclusion at a finite interval endpoint. SymPy tuples, finite sets and intervals independently confirmed every constructed difference.

| Engine and policy | Reassigned answers rejected / 38 | Near misses rejected / 38 | Incorrect credits across both |
| --- | ---: | ---: | ---: |
| VeriMath RC12 or RC13, default math domain | 0 | 0 | 0 |
| VeriMath RC13, declared types | 34 | 38 | 0 |
| Math-Verify 0.9.0 | 38 | 38 | 0 |

The 76 deliberately mismatched pairs provide stronger error controls than the one natural key disagreement. They do not estimate how frequently a model makes a particular mistake.

## Reproduce

Use CPython 3.12 with the public RC12 wheel in a separate environment. Install the candidate checkout and dependencies in the active environment, download the two pinned shards and run the driver from the repository root. It checks their SHA-256 digests, regenerates the shortlist and requires exact agreement with the reviewed IDs. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install . "math-verify[antlr4_13_2]==0.9.0" sympy==1.14.0 pyarrow==26.0.1
python benchmarks/answer_types.py train-00000-of-00020.parquet train-00001-of-00020.parquet --baseline-python path/to/rc12/python --output local-results.json
python benchmarks/scalar_control.py --baseline-python path/to/rc12/python --output local-scalar-control.json
~~~

Timing ran on a Windows 11 x64 Ryzen 7 7840HS with CPython 3.12.16 and the Rust 1.100.1 release build. Each engine used a separate process, one warm-up and 21 timed passes over the same 76 responses. Timings include Python calls, extraction, verification and retrieving the result. They exclude file I/O and process startup. The p95 is the 20th ordered observation. Reference caches and normal library caches were available. Math-Verify received the text following the closed leading reasoning block, used its default extractors with string fallback disabled, and had operand timeouts disabled on Windows. Per-engine extraction, coverage and workload influence the timing. [Math-Verify](https://github.com/huggingface/Math-Verify)

The terminal recording includes interval and tuple grading, set equality, the installed-wheel test suite and a fresh benchmark pass. [Replayable terminal transcript](../examples/answer-types.cast)
