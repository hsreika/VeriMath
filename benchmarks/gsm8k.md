# Grading the archived GSM8K model solutions

RC31 accepts the original annotated reference and the model’s original working. Select `extraction="gsm8k"` in Python or `--gsm8k` in the CLI. The grader reads one final numeric field beginning with `####` or `A:` and compares its value exactly by default. [Python example](../docs/python.md#grading-gsm8k-model-solutions) · [Numeric grammar](../docs/semantics.md#gsm8k-numeric-records)

## Agreement

OpenAI published four model solutions for each of the 1,319 GSM8K test questions, with a binary correctness label on each solution. We checked the original question strings in order, confirmed both archives give the same numeric key for every question, and kept all 5,276 generations. This measures final answers. It does not evaluate the reasoning in the working. [Pinned GSM8K data](https://github.com/openai/grade-school-math/tree/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data) · [Dataset license](https://github.com/openai/grade-school-math/blob/3101c7d5072418e28b9008a6636bde82a006892c/LICENSE)

RC31 and an independent Python `Decimal` implementation agreed on every row. Both found 2,001 correct answers and 3,260 wrong ones. Eleven responses lacked a complete marked answer and four contained an unsupported numeric field. RC31 abstained on those 15. The archive marked all 15 wrong. RC30 completion mode, supplied with an extracted numeric key, abstained on 5,275 rows and graded one bare wrong answer.

The dataset’s published regular expression and Math-Verify’s default parser reproduced all 5,276 binary labels. Nine additional controls distinguish the policies. For example, the source rule rejected `-2.000` against `-2` and credited `7/14` against `7`. RC31 recognized the equal decimals and abstained on the fraction. Both Math-Verify numeric runs abstained on the signed grouped value `+1,200.00` against `1200`. The raw results include every control and all four models’ counts. [Source grading rule](https://github.com/openai/grade-school-math/blob/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/dataset.py) · [Raw results](gsm8k-results.json)

## Elapsed time for 480 original responses

| Grader | Median, ms | p95, ms |
| --- | ---: | ---: |
| Published GSM8K string rule | 0.282 | 0.509 |
| Python exact decimal | 0.836 | 1.246 |
| RC30 scalar, completion mode | 1.220 | 1.990 |
| RC31 scalar, GSM8K mode | 3.303 | 12.363 |
| RC31 batch, one worker | 1.105 | 1.323 |
| RC31 batch, four workers | 0.572 | 0.904 |
| Math-Verify 0.9.0, raw responses | 369.054 | 768.971 |
| Math-Verify 0.9.0, numeric fields | 266.736 | 281.891 |
| Math-Verify PR 92, numeric fields | 262.937 | 405.828 |

Each configuration ran in a fresh CPython 3.12.16 process on Windows 11, AMD Ryzen 7 7840HS (8 cores, 16 threads). VeriMath used a Rust 1.100.1 release build. After the full-corpus check and one sample warm-up, each configuration graded the same 480 responses eleven times (all four models on every eleventh question). p95 is the slowest of those eleven sweeps. Timing includes extraction, comparison and collecting Python verdicts. Input loading, process startup and validation ran outside the timer. Reference caches held 32 keys. Native batches held up to 128 pairs. These timings describe one machine and this input order.

The archived model marker was converted to the source rule’s native `#### ` before timing. Math-Verify raw received the complete response and extracted numeric reference. Its numeric variants received validated, normalized fields, with preprocessing included. Math-Verify timeouts were disabled on Windows. Each configuration had a 240-second process deadline. [Math-Verify comparison checkout](https://github.com/huggingface/Math-Verify/commit/eb44afc815f1ed9d10a91836c2246b8c17c3da97)

## Reproduce

Download [test.jsonl](https://raw.githubusercontent.com/openai/grade-school-math/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data/test.jsonl) and [example_model_solutions.jsonl](https://raw.githubusercontent.com/openai/grade-school-math/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data/example_model_solutions.jsonl) into one directory. The driver checks both SHA-256 digests. Install the [public RC30 wheel](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.30) and RC31 into separate environments at the same Python version. Install the pinned Math-Verify dependencies in the interpreter running the driver. [Dependency pins](requirements.txt)

~~~sh
python benchmarks/gsm8k.py path/to/data --baseline-python path/to/rc30/python --candidate-python path/to/rc31/python --output results.json
~~~

Add `--math-verify-src path/to/checkout` for the ninth row. [Benchmark driver](gsm8k.py) · [Recorded terminal session](../examples/gsm8k.cast)
