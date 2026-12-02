# Grading schoolbook mixed numbers

One OpenR1 clock problem gives the key `21\frac{9}{11}` minutes. Both model responses give `240/11`. At 16:00 the hands are 120° apart. Moving backwards at a relative 5.5° per minute, another 120° of relative motion brings them to the previous equal angle. The elapsed time is exactly `120 / 5.5 = 240/11` minutes. RC33 abstains on the key. RC34 accepts both responses when the caller selects `answer_type="mixed_number"`. [Usage](../docs/python.md#grading-mixed-numbers) · [22-second terminal recording](../examples/mixed-numbers.cast)

## Field coverage

Three pinned OpenR1-Math-220k training shards contain 56 distinct questions with a reference that our independent literal reader recognized as a schoolbook mixed number. We deduplicated by whitespace-normalized question text, kept the first occurrence and graded all 118 original completions for those questions. Selection used the reference before reading any submission. The full sample contains 44 submissions from shard 0, 36 from shard 1 and 38 from shard 19. The driver verifies each shard’s SHA-256. [Selection code](mixed_numbers.py) · [Dataset at the tested revision](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68/all)

The independent reader looks for a single terminal boxed numeral in the submitted answer after an optional reasoning block. Python’s `fractions.Fraction` computes both values. Among the 42 readable pairs there were 41 matches and one difference. The model submitted `2` for the reference `2 2/3`. This measures agreement with the supplied key. Correctness on the original question requires a separate review. The other 76 submissions have no independent label in this evaluation. [Row identifiers, input hashes and verdicts](mixed-numbers-results.json)

| Grader | Matches accepted / 41 | Differences rejected / 1 | Decisions on 76 unlabelled submissions | Total abstentions / 118 |
| --- | ---: | ---: | ---: | ---: |
| RC33 default | 0 | 0 | 0 | 118 |
| RC34 default | 0 | 0 | 0 | 118 |
| RC34 mixed number | 41 | 1 | 0 | 76 |
| Math-Verify 0.9.0 | 41 | 1 | 72 | 4 |

For each of 53 distinct key strings, we also generated its exact improper fraction and a second answer larger by one unit of its reduced denominator. RC34 with the declared rubric and Math-Verify each accepted the 53 equalities and rejected all 53 differences. Property tests cover negative and zero whole parts, sign scope, and equivalent slash and TeX spellings. Regression tests cover invalid syntax, limits and original-source offsets. [Installed-wheel tests](../tests/test_mixed_numbers.py)

## Warm Python API latency

Each cell is milliseconds for one serial sweep through all indicated responses. The narrower workload includes only responses with independent numeric labels. Both configured graders decided all 42 of those pairs. The full-sample timings include the engines’ differing coverage and abstention behavior.

| Grader | 118 responses, median | 118 responses, p95 | 42 labelled, median | 42 labelled, p95 |
| --- | ---: | ---: | ---: | ---: |
| RC33 default | 0.131 | 0.134 | 0.046 | 0.047 |
| RC34 default | 0.132 | 0.137 | 0.047 | 0.047 |
| RC34 mixed number | 1.427 | 1.456 | 0.560 | 0.569 |
| Math-Verify 0.9.0 | 122.358 | 124.675 | 35.208 | 39.140 |

Measurements used Windows 11 x64, AMD Ryzen 7 7840HS, CPython 3.12.16, Rust 1.100.1 release builds, PyArrow 26.0.1, SymPy 1.14.0 and Math-Verify 0.9.0. Each workload has a warm-up followed by 21 timed sweeps. Median and p95 are the 11th and 20th ordered times. Each engine gets complete model responses and reuses its reference cache. The Math-Verify wrapper strips a leading closed thinking block, disables parser fallbacks and disables its signal-based timeouts on Windows. VeriMath uses completion extraction and its standard budgets. Times include the Python calls and result conversion. Interpreter startup, shard reads and labelling occur outside the timed sections. [Benchmark harness](grade_completions.py) · [Individual timing samples](mixed-numbers-results.json)

## Reproduce

Build the RC34 checkout in a Python 3.12 environment. Install the public RC33 wheel in a second environment. Use the three files `all/train-00000-of-00020.parquet`, `all/train-00001-of-00020.parquet` and `all/train-00019-of-00020.parquet` from the pinned revision above. The command below expects them under the short local filenames shown. [Public RC33 wheels](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.33)

~~~sh
python -m pip install . pyarrow==26.0.1 "math-verify[antlr4_13_2]==0.9.0" sympy==1.14.0
python benchmarks/mixed_numbers.py shard0.parquet shard1.parquet shard19.parquet --baseline-python PATH_TO_RC33_PYTHON --math-verify-python PATH_TO_MATH_VERIFY_PYTHON --output local-mixed-numbers.json
~~~
