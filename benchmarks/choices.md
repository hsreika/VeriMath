# Single-choice grading on model completions

Across 3,176 eligible OpenR1 questions, VeriMath graded **1,939** complete model responses. An independent reading of the submitted option agreed with all 1,939 decisions. Fifteen of those responses selected a different option from the reference. VeriMath abstained on 1,237. The evaluation compares submitted labels with dataset keys. It does not independently solve the underlying exam questions.

| Generation zero | First shard | Second shard |
| --- | ---: | ---: |
| Questions scanned | 11,257 | 11,257 |
| Eligible questions | 1,586 | 1,590 |
| Readable matches / mismatches | 1,555 / 9 | 1,557 / 16 |
| VeriMath accepted / rejected | 960 / 5 | 964 / 10 |
| Abstentions on readable matches / mismatches | 595 / 4 | 593 / 6 |
| Answers without an independent label, all ungraded | 22 | 17 |
| Rejected after changing the key to a different legal label | 965 of 1,564 | 974 of 1,573 |

The question must have MCQ metadata, an uppercase reference letter, and one recognizable option alphabet from the prompt. The selector recognizes A–D, A–E and A–F using line markers or bold TeX option markers. Every qualifying question enters the denominator before the generation is inspected. A separate reader checks the terminal label, including boxes embedded in prose. For the changed keys, it advances one letter cyclically from the independently read selection and leaves the full model answer intact. RC8's math verifier abstained on the entire cohort. [Selection and replay code](openr1_choices.py) · [First-shard records](choices-shard0.json) · [Second-shard records](choices-shard1.json)

In the separate stratified mixed-math review, routing eligible multiple-choice questions to the new grader raised decisions from **21 to 24 of 64**. The three additional decisions agreed with the existing review. Two other reviewed matching options occurred inside prose that did not follow the answer-line convention. [Mixed-sample outcomes](openr1-reviewed-choices.json)

## Extraction and timing

| Warm serial sweep, median / p95 | First shard (1,586 answers) | Second shard (1,590 answers) |
| --- | ---: | ---: |
| VeriMath RC9 choice grader | 9.75 / 10.23 ms | 10.08 / 10.71 ms |
| Math-Verify 0.9.0 string extraction and comparison | 134.73 / 138.52 ms | 141.63 / 142.66 ms |

Math-Verify received the question's alphabet through `StringExtractionConfig` with case preservation. Its string extractor can select a label mentioned in the reasoning. Against 3,137 independently readable final selections it agreed on 707, disagreed on 597 and abstained on 1,833. The 597 disagreements comprised 594 rejected matches and three accepted mismatches. It also decided 12 rows without an independent label. These results describe this string-extraction configuration on this particular answer format. Empty extraction was counted as an abstention. [Math-Verify source](https://github.com/huggingface/Math-Verify)

Both engines receive the same references and full text. The harness removes a closed leading reasoning block for Math-Verify, matching VeriMath's native completion policy. The timing includes candidate extraction, grading and Python result retrieval. The host was Windows 11 x64 on a Ryzen 7 7840HS with CPython 3.12.16 and the standard optimized Cargo build. After one warm-up, the driver checked output stability across 21 VeriMath sweeps and five Math-Verify sweeps. At five observations p95 is the maximum. Reference preparation for Math-Verify happens before timing. Its upstream timeouts were disabled on Windows. VeriMath used its default bounds. [Full timing samples](choices-shard0.json) · [Second-shard samples](choices-shard1.json)

## Reproduction

Install the source wheel and the benchmark dependencies, including PyArrow 26.0.1. Install the RC8 wheel in a separate environment. The driver validates the downloaded data by SHA-256 and emits a digest over ordered row IDs and verdicts. [Dependencies](requirements.txt) · [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python benchmarks/openr1_choices.py train-00000-of-00020.parquet --shard-index 0 --baseline-python path/to/rc8/python --output first.json
python benchmarks/openr1_choices.py train-00001-of-00020.parquet --shard-index 1 --baseline-python path/to/rc8/python --output second.json
python benchmarks/review_openr1.py --choices
python -m pytest -q tests
~~~

On Windows, the Rust suite passed 11 tests. The installed release wheel passed 50 Python tests and 32 executable documentation examples. The Rust contract checks all 676 ordered pairs of uppercase labels. A local AddressSanitizer fuzz run executed 35,000 inputs with seed 59 and max length 2,048. When grading from the two-letter alphabet AB, the fuzz target checks that any decided selection matches exactly one possible key.

The one-step CPU GRPO smoke used key B with fixed outputs `B`, `C` and `B/C`. Their observed advantages were +0.5, −0.5 and 0, and the model weights changed. Run `python -m examples.trl_cpu_smoke --choices` in the trainer environment. [Environment and setup](../CONTRIBUTING.md) · [Trainer example](../examples/trl_cpu_smoke.py)

The recorded terminal session exercises all three CLI exit codes, runs the Python suite and times an installed-wheel comparison. To replay it from a checkout, run `asciinema play examples/choices.cast`. [Terminal recording](../examples/choices.cast)
