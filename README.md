# VeriMath

VeriMath grades mathematical answers for AI evaluation, training rewards and educational software. Its Rust engine uses exact arithmetic within a documented mathematical domain. You get a match, a proven difference, or a structured reason to send the answer for review.

[Try the live playground](https://hsreika.github.io/VeriMath/) · [Documentation](https://hsreika.github.io/VeriMath/docs/api.html) · [Reproduce the benchmarks](benchmarks/stable.md)

## Get your first verdict

**v0.1.0 is the first stable release.** Install the Python package from PyPI or use the versioned GitHub downloads. The package name is `verimath` in Python, JavaScript and Rust.

| Environment | Install v0.1.0 |
| --- | --- |
| Python and CLI | Install from PyPI with the quick start below. |
| JavaScript and TypeScript | Download the [npm package](https://github.com/hsreika/VeriMath/releases/download/v0.1.0/verimath-0.1.0.tgz) and run `npm install ./verimath-0.1.0.tgz` |
| Rust | `cargo add --git https://github.com/hsreika/VeriMath.git --tag v0.1.0 --no-default-features verimath` |

~~~sh
python -m pip install verimath==0.1.0
python -m verimath "1/2" "0.5"
~~~

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

~~~python
from verimath import verify

assert verify(r"\frac{1}{2}", "0.5").equivalent is True
assert verify("x < 2", "x <= 2").equivalent is False
result = verify("1", "x/x")
assert result.equivalent is None
print(result.status)  # unsupported_expression
~~~

From the terminal, run `verimath "1/2" "0.5"`. In JavaScript, import `verify` from `"verimath"` and read `result.equivalent` as `true`, `false` or `null`. The Python and Rust APIs also support prepared keys, ordered batches and configurable resource limits. [Python](docs/python.md) · [JavaScript](docs/node.md) · [Rust](docs/rust.md) · [CLI](docs/cli.md)

With uv, install and run the published CLI in a single command.

~~~sh
uvx verimath@0.1.0 "1/2" "0.5"
~~~

### What can it grade?

Exact integers and rationals, finite decimals, univariate polynomials, affine equations and inequalities, intervals, finite sets, and explicit rules for choices, units and tolerances. General symbolic calculus, unconstrained simplification and arbitrary proof checking are outside the supported fragment. For example, cancelling the denominator in `x/x` would discard the domain restriction at zero. [Mathematical semantics](docs/semantics.md)

### What does the evidence show?

On all **456,559** published generations in OpenR1's combined training split, VeriMath issued a decision for **48.74%**. On the separately archived GSM8K set, 5,261 decisions agreed with the supplied labels and 15 responses went to review. The benchmark report gives the input hashes, held-out partition, competitor settings, tail latency and memory measurements. [Full OpenR1 and competitive results](benchmarks/stable.md) · [GSM8K methodology](benchmarks/gsm8k.md)

Grade model answers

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

Download the [four-question example](https://raw.githubusercontent.com/hsreika/VeriMath/v0.1.0/examples/answers.jsonl) into your working directory. Grade every row, then inspect the ambiguous choice on line four.

~~~sh
python -m verimath batch --completion answers.jsonl > verdicts.jsonl
python -m verimath explain --completion --line 4 answers.jsonl
~~~

The first command writes two matches, one mismatch and one ungraded answer, preserving each row’s ID and order. The second marks the ambiguous text (`A or C`) in the original submission and exits with code 2. [JSONL format and diagnostics](docs/cli.md)

Add `--review` to the batch command to rank mismatches, ungraded answers and row errors by reason. The report includes example line numbers you can open with `explain`. [Review a batch](docs/cli.md#review-a-batch)

Before training, you can check the grader against independently labelled responses. Run `python -m verimath check-labels examples/reviewed-answers.jsonl` to see which correct answers would lose credit and which wrong answers would earn it. [Check a grading rubric](docs/cli.md#check-a-grader-against-reviewed-answers)

Add `--workers 4` to grade buffered records on several CPU cores while preserving output order. [CLI options and scaling measurements](docs/cli.md#grading-with-multiple-workers)

The OpenR1 importer reads original model responses from Parquet. To compare several attempts at the same question, use `--all-generations` to export every response in one pass. [Import and grade every response](docs/openr1.md#grade-every-response-to-a-question)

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

The stable release includes four native CLI downloads, the offline HTML checker, an embeddable browser module and the packaged libraries. [Release files and checksums](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0) · [Version history](CHANGELOG.md)

| Where you want to grade | How to start |
| --- | --- |
| Python or a notebook | Install the public wheel with the command above. Regular CPython 3.10+ and free-threaded 3.14 and 3.15 have builds for Windows x64, Apple Silicon macOS 11+, and Linux x86-64 or ARM64 with glibc 2.17+. [Project installation](docs/install.md) · [Colab notebook](https://colab.research.google.com/github/hsreika/VeriMath/blob/main/examples/quickstart.ipynb) |
| Terminal | Download the archive for your operating system, extract it and run the included executable. [Standalone downloads](docs/rust.md#run-the-standalone-cli) |
| Rust | Run `cargo add --git https://github.com/hsreika/VeriMath.git --tag v0.1.0 --no-default-features verimath`. [Rust quick start](docs/rust.md) |
| Node.js or TypeScript | Download the [npm package](https://github.com/hsreika/VeriMath/releases/download/v0.1.0/verimath-0.1.0.tgz) and run `npm install ./verimath-0.1.0.tgz`. The package includes the WebAssembly engine and type declarations. [Node.js quick start](docs/node.md) |
| Web browser | Download the HTML checker and open it offline. A browser module is also available for apps. [Browser quick start](docs/browser.md) |

To check a grading policy, download the [reviewed examples](https://raw.githubusercontent.com/hsreika/VeriMath/v0.1.0/examples/grading-rubrics.jsonl) and run `python -m verimath check-labels grading-rubrics.jsonl`. The 23 rows include a missing required unit, a tolerance boundary and two different answers to a counting question. [Reading the report](docs/cli.md#expecting-human-review)

## Use in evaluation and training

| Tool | How to use it | Build |
| --- | --- | --- |
| Polars | Find repeated multiple-choice questions whose keys point to different option text after shuffling. [Review answer keys in Parquet files](benchmarks/choice-key-review.md#run-the-review) | Example script pinned to RC33 |
| Hugging Face Datasets | Grade a split, keep the selected answer key and reuse saved grades. Read each question’s unit, tolerance or answer type from trusted columns. [Dataset guide and example](docs/huggingface-datasets.md#grade-a-split-with-per-question-rules) | v0.1.0 with the `datasets` extra |
| TRL | Pass `make_reward()` to `GRPOTrainer` or run a CPU step on a pretrained model’s own math answers. [Reward policies](docs/python.md#using-trl) · [Generated-answer example](docs/python.md#train-on-generated-numeric-choices) | v0.1.0, including per-question rubric columns |
| veRL | Grade across Ray workers, accept several keys or require a completed response. [Training with several keys](docs/verl.md#give-credit-for-any-accepted-answer) · [Check for EOS](docs/verl.md#require-a-completed-model-response) | v0.1.0 and the callback file |
| EleutherAI lm-eval | Run GSM8K and see separate rates for matching, different and ungraded answers. [Load the task and replay archived responses](docs/lm-eval.md) | v0.1.0 and the two task files |
| Inspect AI | Add the `verimath/math_answer` scorer to a saved evaluation log. [Install and rescore](docs/inspect.md) | v0.1.0 with the `inspect` extra |

## Field results

Run the benchmark on your installed version to compare labelled grading outcomes, latency and throughput. The same guide links the dataset replays, memory measurements and competitor runs. [Run the benchmark suite](benchmarks/README.md#run-the-benchmark-suite)

RC58 passed all 297 labelled checks. It accepted 14 of 16 reviewed counting submissions and rejected the two wrong answers. [Benchmark report](benchmarks/rc58-suite.json) · [Independent calculations and recording](benchmarks/factorial-counts.md)

RC57 passed all 274 labelled benchmark cases. On a replay of 68,505 OpenR1 responses, it graded 28 additional inequality answers and preserved every earlier decision from RC56. [Benchmark report](benchmarks/rc57-suite.json) · [Endpoint checks and recording](benchmarks/slanted-relations.md)

The RC51 wheel took 0.336 ms to grade 128 short fraction and polynomial pairs through a Python loop, compared with 69.432 ms for Math-Verify 0.9.0 on the same workload. RC51 can award credit when a nonbreaking space hides a conflicting final answer. RC52 introduced the fix. [Benchmarks, limitations and recordings](benchmarks/rc51-comparison.md)

On AQuA's validation split, the RC42 source build read a final choice in 192 of 254 annotated rationales, up from 107 in RC41. Each of the 192 agreed with an independent reading of the submitted letter. [Coverage, timings and nine training-label disagreements](benchmarks/choice-records.md)

On 33,770 original OpenR1 responses, RC30 recovered nine decisions and withdrew ten matches. Nine withdrawals came from multipart responses where a scalar key covered only part of the submission. A repeated correct answer also went to review. [Field results, controls and timings](benchmarks/answer-headings.md)

On a stratified sample of 64 OpenR1 responses, RC14 decided 25. All 25 agreed with the prior review, including one mismatch. The 39 abstentions included 11 reviewed matches and 28 pairs without a correctness label. The benchmark reports both coverage and agreement. [Field review](benchmarks/README.md#stratified-openr1-review) · [Performance comparisons](benchmarks/README.md)

[Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [Development state](docs/state.md) · [Apache 2.0 license](LICENSE)
