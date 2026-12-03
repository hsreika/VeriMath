# Checking reward labels before training

Changing one flag from exact grading to an absolute tolerance of one gave credit to **85 additional wrong answers** on the archived GSM8K model responses. RC40’s `check-labels` command reports the IDs, verdicts and physical lines for each disagreement with a supplied correctness label. [CLI guide and example](../docs/cli.md#check-a-grader-against-reviewed-answers) · [Terminal recording](../examples/check-labels.cast)

| Applied rubric on 5,276 responses | Correct accepts | Correct rejections | False accepts | False rejections | Ungraded |
| --- | ---: | ---: | ---: | ---: | ---: |
| Exact | 2,001 | 3,260 | 0 | 0 | 15 |
| Absolute tolerance of one | 2,001 | 3,175 | 85 | 0 | 15 |

Each of 1,319 questions has four original model responses and four published correctness labels. We checked the two source archives by SHA-256. An independent Python reader extracted each final numeric marker and used decimal arithmetic to predict the effect of the tolerance. All counts, all reported line numbers and all classifications matched. The 15 ungraded responses had published labels of incorrect. Eleven lacked a complete marked answer and four contained an unsupported numeric record. Both runs exited with code 1 because those rows received no grade. The one-unit policy is a sensitivity test across questions with different units. [Dataset and license](gsm8k.md#agreement) · [Measurements](check-labels-results.json)

## Reviewing a key against the question

We reran two complete OpenR1 responses whose submitted expressions had already been reviewed against their original questions. For each we added one deliberately wrong response. Under the published keys the checker found two false rejections of original responses and one false acceptance of a constructed control. The remaining control was rejected correctly. [Question-by-question review](sized-parentheses.md#two-differences-worth-reviewing)

| Question | Correct answer under the stated units | Wrong control |
| --- | --- | --- |
| Exactly one ball in the last box | `(99/100)^99` | `0.38` |
| Population after ten years, in billions | `6*(1+x/100)^10` | `60*(1+x/100)^10` |

The first key rounded an exact probability to three decimal places. The second used ten times the starting population. Substituting the exact probability and the coefficient 6 in the two keys gave two correct acceptances and two correct rejections. The checker then exited with code 0. Independent labels can expose a problem with a key or a grading policy. Selecting the repair still requires reading the question.

## File-to-report timing

On the exact GSM8K workload, the native check took **71.97 ms** at the median and **77.42 ms** at p95. Running the ordinary batch command and joining its JSON verdicts to the same labels in Python took **95.75 ms** and **99.84 ms** respectively. The Python comparison started with all labels in memory. Every run produced the same issues, summaries and exit codes. [Raw timings and input digest](check-labels-results.json)

Both paths used the same installed RC40 wheel and one grading thread on Windows 11 x64, an AMD Ryzen 7 7840HS and CPython 3.12.16. The Rust 1.100.1 wheel was built in release mode. Elapsed time includes CLI startup, reading the 3.37 MB JSONL file and producing the report. Each method ran one warm-up and eleven timed sweeps in alternating order. Source loading, label preparation and checking results were outside the timers. The p95 is the maximum of eleven samples.

## When review is the expected decision

The RC58 source build checks three possible outcomes for a submission. We replayed all 5,276 archived GSM8K responses using an independent final-answer rule. A single marked decimal on the last line was compared with the key using Python Decimal. A missing or ambiguous numeric ending called for review. This assigns a project-specific review label to 15 responses. The original dataset labels are binary. [Pinned source and extraction policy](gsm8k.md) · [Replay code](review_decisions.py)

| Grading policy | Correct accept | Correct reject | Correct review | Wrong answer credited |
| --- | ---: | ---: | ---: | ---: |
| Exact numeric equality | 2,001 | 3,260 | 15 | 0 |
| Absolute tolerance of one | 2,001 | 3,175 | 15 | 85 |

The checker flagged the same 85 lines identified by independent decimal arithmetic. Processing the full file took 173.45 ms at the median and 387.78 ms at p95 on Windows 11, Ryzen 7 7840HS, CPython 3.12.16 and a Rust 1.100.1 release build. This includes starting the CLI and reading and grading the file. We used one warm-up and eleven timed runs, with the largest sample as p95. [Raw counts, hashes and timing samples](review-decisions-results.json)

The initial review-label benchmark ran 19 authored examples with per-question rubrics. RC57 agreed on 17 and sent both cubic-centimetre submissions to review. RC58 accepted 1,000 cm³ and rejected 100 cm³ against a one-litre key. Both builds agreed with the 274 previous checks. These cases exercise specified boundaries and do not estimate grading accuracy on new questions. [The 19 labelled examples](https://github.com/hsreika/VeriMath/blob/e1a66e4228fe3625e7a699e42c26563624d1f773/examples/grading-rubrics.jsonl) · [Watch the CLI](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/review-decisions.mp4) · [Terminal transcript](../examples/review-decisions.cast)

From a checkout with the RC58 wheel installed and the two pinned GSM8K files in `data/`, run the following commands.

~~~sh
python -m verimath check-labels examples/grading-rubrics.jsonl
python benchmarks/review_decisions.py data --output review-decisions.json
~~~

## Reproduce

Download the pinned GSM8K test and model-solution files into one directory. Export first-generation JSONL for the first two pinned OpenR1 shards. From a source installation of RC40 on Python 3.11 or later, run the following command. It checks both original GSM8K file digests and both OpenR1 exports. [GSM8K source files](https://github.com/openai/grade-school-math/tree/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data) · [OpenR1 export commands](parallel-jsonl.md#reproduce) · [Benchmark driver](check_labels.py)

~~~sh
python benchmarks/check_labels.py gsm8k-data shard0.jsonl shard1.jsonl --output local-results.json
~~~
