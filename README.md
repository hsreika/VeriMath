# VeriMath

VeriMath grades mathematical answers with exact arithmetic in Rust. Use it to score model completions, check an answer key, or review a dataset. A result tells you when two answers agree, when they differ, and when the verifier needs to abstain.

~~~python
from verimath import verify

assert verify(expected=r"\frac{1}{2}", actual="0.5").equivalent is True
assert verify("x < 2", "x <= 2").equivalent is False
assert verify("1", "x/x").equivalent is None  # Division by x needs domain analysis.
~~~

When `equivalent` is `None`, read `status` to distinguish unsupported math, a malformed answer and an execution failure.

## Get your first verdict

**Install the Python library and CLI** in your Python environment. The public RC30 wheels support GIL-enabled CPython 3.10+ on Windows x64, Apple Silicon macOS 11+, and Linux x86-64 or ARM64 with glibc 2.17+. [Release files](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.30) · [Build options and supported features](#choose-a-build)

~~~sh
python -m pip install --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.30 verimath==0.1.0rc30
python -m verimath "1/2" "0.5"
~~~

**Try the CLI with uv.** If you already use uv on a supported platform, this one command runs the same public release in a cached environment.

~~~sh
uvx --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.30 verimath@0.1.0rc30 "1/2" "0.5"
~~~

Both CLI invocations print the same verdict. For a single pair the exit code is **0** for a match, **1** for a difference and **2** for an ungraded answer or invalid invocation.

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

To try the Python API in your browser, open the [editable Colab notebook](https://colab.research.google.com/github/hsreika/VeriMath/blob/main/examples/quickstart.ipynb). [Read the notebook on GitHub](examples/quickstart.ipynb) · [Installation timings and recordings](benchmarks/README.md#time-to-first-verdict)

**Use the Rust library.** Add VeriMath as a Cargo dependency to grade directly in a Rust application. The library-only configuration includes parallel batches and prepared references. [Runnable Rust quick start and Cargo features](docs/rust.md)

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

Download the [four-question example](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.30/answers.jsonl) into your working directory. Grade every row, then inspect the ambiguous choice on line four.

~~~sh
python -m verimath batch --completion answers.jsonl > verdicts.jsonl
python -m verimath explain --completion --line 4 answers.jsonl
~~~

The first command writes two matches, one mismatch and one ungraded answer, preserving each row’s ID and order. The second marks the ambiguous text (`A or C`) in the original submission and exits with code 2. [JSONL format and diagnostics](docs/cli.md) · [Watch RC30 grade Markdown answers](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.30/verimath-rc30-answer-headings.mp4)

Add `--review` to the batch command to rank mismatches, ungraded answers and row errors by reason. The report includes example line numbers you can open with `explain`. [Review a batch](docs/cli.md#review-a-batch)

Add `--workers 4` to grade buffered records on several CPU cores while preserving output order. [CLI options and scaling measurements](docs/cli.md#grading-with-multiple-workers)

Have an OpenR1 Parquet shard? The optional OpenR1 importer preserves the original responses and uses the question’s declared options to grade letter keys. [Import, grade and inspect a shard](docs/openr1.md)

For a Python dataset that exceeds memory or the single-batch limit, RC32’s `verify_iter` grades a generator of answer pairs and yields each verdict in order. [Stream a Python dataset](docs/python.md#grading-a-stream-of-pairs)

Source and CI wheels from RC31 onward can grade original GSM8K keys and model solutions with `--gsm8k`. On 5,276 archived submissions, every one of its 5,261 decisions agreed with the published label. [Grading example](docs/python.md#grading-gsm8k-model-solutions) · [Benchmark and recording](benchmarks/gsm8k.md)

## Choose a build

| Capability | Earlier RC14 | Public RC30 |
| --- | --- | --- |
| Fractions, exact square-root constants, single-variable polynomials and affine solution sets | Yes | Yes |
| Question-declared tuples, sets, intervals, variables and multiple-choice labels | Yes | Yes |
| Prepared keys, ordered batches, source diagnostics and final-answer extraction | Yes | Yes |
| Ordered part ratios such as `2:3:5`, including rescaled answers | — | Yes |
| Numeric coefficients such as `2x^2` or `3n` with a declared `n` | Write `2*x^2` or `3*n` | Yes |
| Exact π expressions, absolute tolerances, units, percentages and solution-set counterexamples | — | Yes |
| Ordered parallel JSONL grading and hash answer headings | — | Yes |
| Linux wheels | x86-64, glibc 2.34+ | x86-64 and ARM64, glibc 2.17+ |

On free-threaded CPython, use an RC33 CI wheel. Choose `cp314-cp314t` for 3.14t or `cp315-abi3.abi3t` for 3.15t. [Installation and threading measurements](benchmarks/free-threaded.md)

To build from source, install from a checkout with Rust and a native linker using `python -m pip install .`. For the standalone Rust CLI, use `cargo install --path . --locked`. To use a built wheel, open a successful main CI run, download the artifact for your platform and install the downloaded `.whl` file with pip. GitHub requires sign-in for CI downloads. [Main builds](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml?query=branch%3Amain) · [Math semantics and limits](docs/semantics.md) · [Python API](docs/python.md)

## Use in evaluation and training

| Tool | How to use it | Build |
| --- | --- | --- |
| TRL | Pass `make_reward()` to `GRPOTrainer`. Matches earn 1, differences earn 0, and ungraded submissions return `None` by default. [Reward policies](docs/python.md#using-trl) | RC30, including per-question rubric columns |
| veRL | Load the example callback in the naive reward manager. Choose how to handle ungraded submissions. [Configuration and CPU test](docs/verl.md) | RC30 and the callback file |
| Inspect AI | Add the `verimath/math_answer` scorer to a saved evaluation log. [Install and rescore](docs/inspect.md) | RC30 with the `inspect` extra |

## Field results

On 33,770 original OpenR1 responses, RC30 recovered nine decisions and withdrew ten matches. Nine withdrawals came from multipart responses where a scalar key covered only part of the submission. A repeated correct answer also went to review. [Field results, controls and timings](benchmarks/answer-headings.md)

On a stratified sample of 64 OpenR1 responses, RC14 decided 25. All 25 agreed with the prior review, including one mismatch. The 39 abstentions included 11 reviewed matches and 28 pairs without a correctness label. The benchmark reports both coverage and agreement. [Field review](benchmarks/README.md#stratified-openr1-review) · [Performance comparisons](benchmarks/README.md)

[Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [Development state](docs/state.md) · [Apache 2.0 license](LICENSE)
