# Does the completion actually submit an answer?

The public RC10 wheel awarded full credit for `Do not submit $\boxed{3}$.` against a key of 3. RC12's completion grader returns `inconclusive` for that input and now reads unboxed declarations such as `Final answer: 4`. When the prompt specifies an output format, `final_line` requires one explicit submission and permits intermediate boxes in the reasoning. [Executable examples](../docs/python.md#grading-a-final-answer-line)

## Existing model responses

We graded the first generation of the first 1,024 rows in each of two pinned OpenR1 all/train shards. Each grader received the original answer and complete generation. The question and reference determine whether an option alphabet can be supplied. The same 909 responses received the same mathematical decisions in both completion graders. RC12 gained one match, row `ef824274-cb3a-5fb0-950a-e89e834623a0`. Its reference is 36 and its final text places a boxed 36 below a Markdown final-answer heading. The denominator includes unsupported references and eight resource-limit results. [Raw counts, row changes, digests and timings](extraction-results.json)

| Extraction policy | Matches | Mismatches | Ungraded | Median per 2,048 | p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| RC11 completion | 892 | 17 | 1,139 | 158.03 ms | 170.93 ms |
| RC12 completion | 893 | 17 | 1,138 | 154.93 ms | 173.68 ms |
| RC12 final line | 1 | 0 | 2,047 | 154.57 ms | 181.23 ms |

These historical generations did not receive the final-line prompt. Only one produced a gradeable response under that contract. The two ordered samples measure coverage. Independently labelled model errors would be needed to estimate real-world false-credit rates.

## Responses with known submissions

We kept the complete leading reasoning block from the first 64 eligible integer-key responses on each shard. The block had to be closed, contain no nested opener and fit within 64,000 bytes before its closing tag. For each of those 128 blocks we supplied six endings. Three declare a plain match, an off-by-one mismatch or a boxed match. The other three reject the boxed key, state it only as an upper bound or declare two conflicting answers. Under our grading policy each of these last three should abstain.

| Grader | Correct match / 256 | Correct mismatch / 128 | Correct abstention / 384 | Credit without a submission | Abstained on a submission |
| --- | ---: | ---: | ---: | ---: | ---: |
| RC11 completion | 128 | 0 | 0 | 384 | 256 |
| RC12 completion | 256 | 128 | 384 | 0 | 0 |
| RC12 final line | 256 | 128 | 384 | 0 | 0 |
| Math-Verify 0.9.0 | 256 | 128 | 0 | 384 | 0 |

Math-Verify received the same final text after removal of the known leading reasoning block, with its default extraction configurations, string fallback disabled, and operand timeouts disabled on Windows. We counted an empty extraction as an abstention. The table measures agreement with this project's submission policy on six constructed endings. It cannot establish their prevalence or rank the engines on general math accuracy. [Math-Verify](https://github.com/huggingface/Math-Verify) · [Workload construction and scoring](extraction.py)

A separate 45-case fixture covers choice labels, UTF-8 text, qualification, conflicting statements, malformed reasoning tags and accepted forms. RC12 matched every label for both policies. RC11's flexible policy awarded 17 credits and one penalty on cases labelled for abstention and abstained on eight submissions. The same fixtures exercise scalar, prepared, batch and TRL results. [Labelled inputs](../fixtures/completions.json) · [Wheel tests](../tests/test_extraction.py)

## Reproduction

The timing includes launching the wheel CLI, piping UTF-8 JSON Lines through it and collecting the output. After one warm-up per policy, 21 fresh processes per policy ran in rotating order. Every output row and its ID were checked on every repeat. The p95 is the 20th sorted measurement. The host was a Windows 11 x64 Ryzen 7 7840HS with CPython 3.12.16. RC12 used Rust 1.100.1 in release mode. Timings varied between processes and hardware can affect the result.

Build the RC11 baseline at commit `3fccf84368abdc908f3662a1998f30570075a806` in a separate Python environment, or install its hosted wheel. Install RC12 and the benchmark dependencies in the candidate environment. Download the pinned shards into the working directory. The driver checks both Parquet digests before generating inputs. [RC11 source](https://github.com/hsreika/VeriMath/tree/3fccf84368abdc908f3662a1998f30570075a806) · [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install . "math-verify[antlr4_13_2]==0.9.0" pyarrow==26.0.1
python benchmarks/extraction.py train-00000-of-00020.parquet train-00001-of-00020.parquet --baseline-python path/to/rc11/python --output local-results.json
~~~

The timestamped recording captures a rejected box, an exact square-root submission, the three-way TRL reward, the Python test suite and a fresh benchmark run. [Terminal transcript](../examples/completions.cast) · [Download the MP4](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.12/verimath-rc12-verification.mp4)
