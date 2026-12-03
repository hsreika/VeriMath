# VeriMath

VeriMath compares mathematical answers using exact arithmetic in Rust. Use it to grade model responses or audit an answer key. Each result distinguishes a match, a mathematical difference, and an answer that needs review.

## Get your first verdict

In your Python environment, install the public RC51 wheel and grade a fraction. The download is available without signing in. [Set up an environment or add a project dependency](docs/install.md) · [Supported platforms and builds](#choose-a-build)

~~~sh
python -m pip install --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.51 verimath==0.1.0rc51
python -m verimath "1/2" "0.5"
~~~

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

~~~python
from verimath import verify

assert verify(expected=r"\frac{1}{2}", actual="0.5").equivalent is True
assert verify("x < 2", "x <= 2").equivalent is False
assert verify("1", "x/x").equivalent is None  # Division by x needs domain analysis.
~~~

When `equivalent` is `None`, read `status` to distinguish unsupported math, a malformed answer and an execution failure. The single-pair CLI exits with 0 for a match, 1 for a difference and 2 for an ungraded answer or invalid invocation. [Choose a grading rule](docs/python.md#choose-a-grading-rule)

If you already have uv, try the CLI in one command. For a project you will share with others, save the release source in its dependency configuration. [Use uv in a project](docs/install.md#with-uv)

~~~sh
uvx --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.51 verimath@0.1.0rc51 "1/2" "0.5"
~~~

For a terminal-only install, download the standalone grader for Windows, macOS or Linux from the public release. Rust and JavaScript have their own library quick starts. The offline HTML checker is available from a signed-in GitHub build. [Standalone CLI](docs/rust.md#run-the-standalone-cli) · [Rust library](docs/rust.md) · [Node.js and TypeScript](docs/node.md) · [Offline browser checker](docs/browser.md) · [Editable notebook](https://colab.research.google.com/github/hsreika/VeriMath/blob/main/examples/quickstart.ipynb)

## Grade model answers

Use `Verifier(completion=True)` when a submission includes working. It looks for a declared final answer or a terminal box. The answer key always uses strict parsing. For a prompt you control, `extraction="final_line"` requires an explicit final answer line and allows intermediate boxes earlier in the response. [Extraction rules](docs/python.md#grading-a-final-answer-line)

~~~python
from verimath import Verifier

grader = Verifier(completion=True)
key = grader.prepare("(x+1)^2")
assert key.verify(r"My final answer is \boxed{x^2+2*x+1}.").equivalent is True

assert grader.verify("3", "### Final Answer\n2\nFinal answer: 3").equivalent is None

results = grader.verify_batch([("1/2", ".5"), ("1", "1/0")])
assert [r.equivalent for r in results] == [True, None]
assert results[1].status == "inconclusive"
~~~

## Grade a dataset

Download the [four-question example](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.51/answers.jsonl) into your working directory. Grade every row, then inspect the ambiguous choice on line four.

~~~sh
python -m verimath batch --completion answers.jsonl > verdicts.jsonl
python -m verimath explain --completion --line 4 answers.jsonl
~~~

The first command writes two matches, one mismatch and one ungraded answer, preserving each row’s ID and order. The second marks the ambiguous text (`A or C`) in the original submission and exits with code 2. [JSONL format and diagnostics](docs/cli.md)

Add `--review` to the batch command to rank mismatches, ungraded answers and row errors by reason. The report includes example line numbers you can open with `explain`. [Review a batch](docs/cli.md#review-a-batch)

Before training, the RC40 source build can check the grader against independently labelled responses. Run `python -m verimath check-labels examples/reviewed-answers.jsonl` to see which correct answers would lose credit and which wrong answers would earn it. [Check a grading rubric](docs/cli.md#check-a-grader-against-reviewed-answers)

Add `--workers 4` to grade buffered records on several CPU cores while preserving output order. [CLI options and scaling measurements](docs/cli.md#grading-with-multiple-workers)

Have an OpenR1 Parquet shard? The optional OpenR1 importer preserves the original responses and uses the question’s declared options to grade letter keys. [Import, grade and inspect a shard](docs/openr1.md)

Stream a Python dataset by passing an iterable of answer pairs to `verify_iter`. For GSM8K, pass the original marked answer key and each model response.

~~~python
from verimath import Verifier, verify_iter

grader = Verifier(extraction="gsm8k", workers=4)
key = "Four cases at 300 each.\n#### 1,200"
responses = ["A: 1200.00", "A: 1250", "Still working."]
results = verify_iter(((key, text) for text in responses), verifier=grader)
assert [r.equivalent for r in results] == [True, False, None]
~~~

On 5,276 archived GSM8K responses, all 5,261 decisions agreed with the published label. The remaining 15 responses had a missing or malformed final answer. [Streaming guide](docs/python.md#grading-a-stream-of-pairs) · [Dataset benchmark](benchmarks/gsm8k.md)

## Choose a build

The public RC51 wheels support regular CPython 3.10+ and free-threaded CPython 3.14 and 3.15 on Windows x64, Apple Silicon macOS 11+, and Linux x86-64 or ARM64 with glibc 2.17+. RC51 grades exact fractions, square roots and π, one-variable polynomials, sets, intervals, tuples, choices, physical units and percentages. [Release files](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.51) · [Public RC51 API](https://github.com/hsreika/VeriMath/blob/v0.1.0-rc.51/docs/python.md) · [Platform support and recording](benchmarks/free-threaded.md)

| Included in RC51 | First available | Example |
| --- | --- | --- |
| Schoolbook mixed numbers, including quantities | RC34 for numbers, RC35 for quantities | [Grade a mixed fraction](docs/python.md#grading-mixed-numbers) |
| A submitted answer explicitly marked as approximate | RC36 | [Read an approximate submission](docs/python.md#reading-an-approximate-submission) |
| Factored polynomial products and TeX-sized parentheses | RC38 for products, RC39 for sized groups | [Compare factored forms](docs/semantics.md#factored-polynomials) |
| Validate rewards against independent labels | RC40 | [Check a grader](docs/cli.md#check-a-grader-against-reviewed-answers) |
| Degree and radian conversion | RC43 | [Grade angles](docs/python.md#grading-angles) |
| Metric area conversion | RC45 | [Grade areas](docs/python.md#grading-areas) |
| Several acceptable answers for a training question | RC46 | [Use a list of keys in TRL](docs/python.md#rewarding-any-of-several-accepted-answers) |
| Reuse several accepted answers in a Python application | RC48 | [Prepare a question once](docs/python.md#reusing-several-accepted-answers) |
| Grade or audit a file with several accepted answers per question | RC49 | [Use alternative keys in JSON Lines](docs/cli.md#grading-several-accepted-answers) |
| Grade a Hugging Face dataset with several accepted answers per question | RC51 | [Grade a dataset split](docs/huggingface-datasets.md#grade-several-accepted-answers) |
| Grade counting questions with exact binomial coefficients | RC50 | [Grade counts](docs/python.md#grading-counts) |

To install the source build, check out this repository and run `python -m pip install .` with Rust and a native linker available. For the standalone Rust CLI, use `cargo install --path . --locked`. Signed-in GitHub users can also download wheels from successful main CI runs. [Main builds](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml?query=branch%3Amain)

## Use in evaluation and training

| Tool | How to use it | Build |
| --- | --- | --- |
| Polars | Find repeated multiple-choice questions whose keys point to different option text after shuffling. [Review answer keys in Parquet files](benchmarks/choice-key-review.md#run-the-review) | Example script pinned to RC33 |
| Hugging Face Datasets | Grade a dataset split, keep the selected key for questions with several accepted answers, and reuse saved grades. [Grade a dataset split](docs/huggingface-datasets.md) | RC51 with the `datasets` extra |
| TRL | Pass `make_reward()` to `GRPOTrainer` or run a CPU step on a pretrained model’s own math answers. [Reward policies](docs/python.md#using-trl) · [Generated-answer example](docs/python.md#train-on-generated-numeric-choices) | RC51, including per-question rubric columns |
| veRL | Grade across Ray workers with a fixed rule or per-question answer keys. Carry rewards into a CPU policy update. [Configuration and example](docs/verl.md#train-on-questions-with-different-grading-rules) | RC51 and the callback file |
| EleutherAI lm-eval | Run GSM8K and see separate rates for matching, different and ungraded answers. [Load the task and replay archived responses](docs/lm-eval.md) | RC51 and the two task files |
| Inspect AI | Add the `verimath/math_answer` scorer to a saved evaluation log. [Install and rescore](docs/inspect.md) | RC51 with the `inspect` extra |

## Field results

The public RC51 wheel took 0.336 ms to grade 128 short fraction and polynomial pairs through a Python loop, compared with 69.432 ms for Math-Verify 0.9.0 on the same workload. RC51 can award credit when a nonbreaking space hides a conflicting final answer. The fix is available on main in RC52. [Benchmarks, limitations and recordings](benchmarks/rc51-comparison.md)

On AQuA's validation split, the RC42 source build read a final choice in 192 of 254 annotated rationales, up from 107 in RC41. Each of the 192 agreed with an independent reading of the submitted letter. [Coverage, timings and nine training-label disagreements](benchmarks/choice-records.md)

On 33,770 original OpenR1 responses, RC30 recovered nine decisions and withdrew ten matches. Nine withdrawals came from multipart responses where a scalar key covered only part of the submission. A repeated correct answer also went to review. [Field results, controls and timings](benchmarks/answer-headings.md)

On a stratified sample of 64 OpenR1 responses, RC14 decided 25. All 25 agreed with the prior review, including one mismatch. The 39 abstentions included 11 reviewed matches and 28 pairs without a correctness label. The benchmark reports both coverage and agreement. [Field review](benchmarks/README.md#stratified-openr1-review) · [Performance comparisons](benchmarks/README.md)

[Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [Development state](docs/state.md) · [Apache 2.0 license](LICENSE)
