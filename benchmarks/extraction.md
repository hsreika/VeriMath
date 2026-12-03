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

## Final markers inside unfinished examples

The public RC51 command-line grader awarded credit for a matching `Final answer: 7` inside an unfinished Markdown code example. It also issued a mathematical mismatch when the number in that example differed from the key. Source RC53 returns `inconclusive` in both cases and reports the opening fence’s byte offset. A final answer submitted after a closed example still receives its ordinary grade. [Terminal recording](../examples/final-line-fences.cast) · [Python example](../docs/python.md#grading-a-final-answer-line)

We took the 5,261 GSM8K model responses whose submitted decimals could be independently compared with the key. We preserved the working and constructed three endings per response. Each used the same final number. For the unfinished case, an explicit “Example output only” line and an opening fence preceded the marker. The closed control put a sample expression inside the fence and submitted the number after the closer. [Pinned GSM8K data](https://github.com/openai/grade-school-math/tree/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data)

| Ending | RC51 matches / differences / ungraded | RC53 matches / differences / ungraded |
| --- | ---: | ---: |
| Ordinary final line | 2,001 / 3,260 / 0 | 2,001 / 3,260 / 0 |
| Final line inside unfinished example | 2,001 / 3,260 / 0 | 0 / 0 / 5,261 |
| Final line after closed example | 2,001 / 3,260 / 0 | 2,001 / 3,260 / 0 |

In a separate replay, both builds produced byte-identical JSON Lines output for all 68,505 original generations in OpenR1 training shards 0, 1 and 19 under final-line grading. Only 70 original responses ended with the required marker, and 17 received a match under that protocol. The unfinished examples above are controlled edits. [OpenR1 shards](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68/all) · [Counts, output hash and timings](final-line-fences-results.json)

On a Ryzen 7 7840HS running Windows 11 x64, the median for 930 controls was 16.525 ms for RC51 and 17.886 ms for RC53. The 95th percentiles were 17.864 and 18.427 ms. Each measurement covered starting the native release-mode CLI, sending the batch, receiving its output and waiting for exit. We selected all three controls from every seventeenth eligible source index, warmed both versions once, alternated their order over 11 timed sweeps and checked every timed output against the warm-up.

The driver checks the source file hashes. Supply the two standalone binaries, the directory containing the original GSM8K files and the three OpenR1 Parquet files in shard order. Use Python 3.11+ with PyArrow and the VeriMath Python package installed. [Benchmark driver](final_line_fences.py)

~~~sh
python benchmarks/final_line_fences.py path/to/rc51/verimath path/to/candidate/verimath gsm8k train-00000-of-00020.parquet train-00001-of-00020.parquet train-00019-of-00020.parquet --output results.json
~~~

## When a box marks only one factor

PyPI v0.1.0 accepted `2 \cdot\, \boxed{3}` for a key of 3 and rejected it for a key of 6. The product is 6. The thin space between the multiplication sign and the box hid the surrounding operation from completion-mode grading. The source build sends both comparisons to review. Writing `\boxed{2 \cdot 3}` submits the whole product and earns credit for 6. [Recorded public and source CLI runs](../examples/boxed-factors.cast)

Ten labelled controls cover invisible TeX spacing, a middle dot, a fraction slash, an unclosed display, a conflicting declaration and two complete submissions. Seven partial or malformed cases received a decision in v0.1.0 (six acceptances and one rejection). The source build withheld all seven, continued to withhold the conflict, and accepted both complete answers. The installed unit tests also check UTF-8 diagnostic offsets with bare, dollar-wrapped and parenthesized boxes. [Controls](../fixtures/completions.json) · [Offset and unit tests](../tests/test_extraction.py)

On the pinned OpenR1 split, all 20 shard fingerprints matched the stable baseline across 456,559 original generations. The controlled cases demonstrate a reproducible grading error. This replay found no natural verdict changes. [Full replay instructions and reference fingerprints](stable.md#openr1-all-questions-and-generations)

On Windows 11 x64 (Ryzen 7 7840HS, CPython 3.12.16), 320 comparisons took a median 0.461 ms on v0.1.0 and 0.464 ms on the source build. The respective p95s were 0.578 and 0.549 ms. Each process warmed its verifier before 21 sweeps over the same ten cases repeated 32 times. Run the following from this checkout with each installed engine. [Timing implementation](grade_completions.py)

~~~python
import json
from pathlib import Path
from benchmarks.grade_completions import measure

fixtures = json.loads(Path("fixtures/completions.json").read_bytes())
cases = [dict(row, label=row["completion"]) for row in fixtures if row["id"].startswith("box-context-")]
result = measure("verimath", {"field": cases * 32}, None)
print(result["field"]["decisions"][:len(cases)], result["median_ms"], result["p95_ms"])
~~~
