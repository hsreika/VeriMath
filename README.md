# VeriMath

VeriMath grades mathematical answers with exact arithmetic in Rust. Use it to score model completions, check an answer key, or review a dataset. A result tells you when two answers agree, when they differ, and when the verifier needs to abstain.

~~~python
from verimath import verify

assert verify(expected=r"\frac{1}{2}", actual="0.5").equivalent is True
assert verify("x < 2", "x <= 2").equivalent is False
assert verify("1", "x/x").equivalent is None  # Division by x needs domain analysis.
~~~

When `equivalent` is `None`, read `status` to distinguish unsupported math, a malformed answer and an execution failure. For questions with units, rounding, choices or ordered answers, choose the rule the question calls for. [Choose a grading rule](docs/python.md#choose-a-grading-rule)

## Get your first verdict

**Open the offline answer checker.** Download the single HTML file from a successful browser build and open it locally. Try an answer or a worked solution and see the verdict, reason and source location. The file includes the Rust grader and works offline. [Download instructions and demo](docs/browser.md)

**Install the Python library and CLI** in your Python environment. The public RC33 wheels support regular CPython 3.10+ and free-threaded CPython 3.14 and 3.15 on Windows x64, Apple Silicon macOS 11+, and Linux x86-64 or ARM64 with glibc 2.17+. [Release files](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.33) · [Build options and supported features](#choose-a-build)

~~~sh
python -m pip install --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.33 verimath==0.1.0rc33
python -m verimath "1/2" "0.5"
~~~

**Try the CLI with uv.** If you already use uv on a supported platform, this one command runs the same public release in a cached environment.

~~~sh
uvx --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.33 verimath@0.1.0rc33 "1/2" "0.5"
~~~

Both CLI invocations print the same verdict. For a single pair the exit code is **0** for a match, **1** for a difference and **2** for an ungraded answer or invalid invocation.

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

To try the Python API in your browser, open the [editable Colab notebook](https://colab.research.google.com/github/hsreika/VeriMath/blob/main/examples/quickstart.ipynb). [Read the notebook on GitHub](examples/quickstart.ipynb) · [Installation timings and recordings](benchmarks/README.md#time-to-first-verdict)

**Use the Rust library.** Add VeriMath as a Cargo dependency to grade directly in a Rust application. The library-only configuration includes parallel batches and prepared references. [Runnable Rust quick start and Cargo features](docs/rust.md)

**Use JavaScript or TypeScript.** Call `verify("1/2", ".5")` directly in Node.js. One WebAssembly bundle includes the Rust grader and TypeScript declarations. Download it from a successful Node.js build or build it locally. [Node.js quick start](docs/node.md)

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

Download the [four-question example](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.33/answers.jsonl) into your working directory. Grade every row, then inspect the ambiguous choice on line four.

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

The public quick start installs RC33. It includes exact fractions, square roots and π, one-variable polynomials, sets, intervals, tuples, choices, physical units and percentage grading. Prepared keys, ordered batches, streaming and source diagnostics work in the same wheel. [Public RC33 API](https://github.com/hsreika/VeriMath/blob/v0.1.0-rc.33/docs/python.md) · [Platform support and recording](benchmarks/free-threaded.md) · [Earlier RC14 documentation](https://github.com/hsreika/VeriMath/blob/v0.1.0-rc.14/README.md)

| When you need a newer build | First source build | Example |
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

To install the source build, check out this repository and run `python -m pip install .` with Rust and a native linker available. For the standalone Rust CLI, use `cargo install --path . --locked`. Signed-in GitHub users can also download wheels from successful main CI runs. [Main builds](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml?query=branch%3Amain)

## Use in evaluation and training

| Tool | How to use it | Build |
| --- | --- | --- |
| Polars | Find repeated multiple-choice questions whose keys point to different option text after shuffling. [Review answer keys in Parquet files](benchmarks/choice-key-review.md#run-the-review) | Public RC33 and the example script |
| Hugging Face Datasets | Grade two text columns and keep each verdict with its row. Repeat runs can reuse the saved grades. [Grade a dataset split](docs/huggingface-datasets.md) | RC41 with the `datasets` extra, or public RC33 with the adapter file |
| TRL | Pass `make_reward()` to `GRPOTrainer` or run a CPU step on a pretrained model’s own math answers. [Reward policies](docs/python.md#using-trl) · [Generated-answer example](docs/python.md#train-on-generated-numeric-choices) | RC33, including per-question rubric columns |
| veRL | Grade across Ray workers with a fixed rule or per-question answer keys. Carry rewards into a CPU policy update. [Configuration and example](docs/verl.md#train-on-questions-with-different-grading-rules) | RC33 and the callback file |
| Inspect AI | Add the `verimath/math_answer` scorer to a saved evaluation log. [Install and rescore](docs/inspect.md) | RC33 with the `inspect` extra |

## Field results

On AQuA's validation split, the RC42 source build read a final choice in 192 of 254 annotated rationales, up from 107 in RC41. Each of the 192 agreed with an independent reading of the submitted letter. [Coverage, timings and nine training-label disagreements](benchmarks/choice-records.md)

On 33,770 original OpenR1 responses, RC30 recovered nine decisions and withdrew ten matches. Nine withdrawals came from multipart responses where a scalar key covered only part of the submission. A repeated correct answer also went to review. [Field results, controls and timings](benchmarks/answer-headings.md)

On a stratified sample of 64 OpenR1 responses, RC14 decided 25. All 25 agreed with the prior review, including one mismatch. The 39 abstentions included 11 reviewed matches and 28 pairs without a correctness label. The benchmark reports both coverage and agreement. [Field review](benchmarks/README.md#stratified-openr1-review) · [Performance comparisons](benchmarks/README.md)

[Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [Development state](docs/state.md) · [Apache 2.0 license](LICENSE)
