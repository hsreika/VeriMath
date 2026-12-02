# VeriMath

VeriMath grades exact mathematical answers in Rust. It compares fractions, square-root constants, polynomials in one variable, and real solution sets of affine inequalities, including absolute values. Every result carries a reason. A grader can distinguish a wrong answer from one it couldn't evaluate.

~~~python
from verimath import verify

verify(expected="|2*x-1| <= 3", actual="-1 <= x <= 2").equivalent  # True
verify("x < 2", "x <= 2").equivalent                               # False
verify("x/x", "1").status                                          # 'unsupported_expression'
~~~

## Get your first verdict

Try the editable [quick start in Colab](https://colab.research.google.com/github/hsreika/VeriMath/blob/main/examples/quickstart.ipynb), or [read its examples on GitHub](examples/quickstart.ipynb).

With GIL-enabled CPython 3.10 or later, run these commands in your Python environment. Pip selects a tested wheel for Windows x64, Apple Silicon macOS 11+, or x86-64 Linux with glibc 2.34+. [Release files](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.14)

~~~sh
python -m pip install --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.14 verimath==0.1.0rc14
python -m verimath "1/2" "0.5"
~~~

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

The same install provides `from verimath import verify` and the `verimath` terminal command. Try `verimath --help` for command usage or `help(verify)` in Python. For a single pair, exit code **0** means equivalent, **1** means different, and **2** means ungraded or invalid invocation. [Timed install and terminal recording](benchmarks/README.md#time-to-first-verdict)

Linux ARM64 users and x86-64 users with glibc 2.17–2.33 can download a manylinux2014 wheel from a successful `main` build. Open its Artifacts section, choose the filename ending in your architecture, and run `python -m pip install ./WHEEL_FILENAME.whl` with the downloaded filename. GitHub requires sign-in for CI artifact downloads. [Main builds](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml?query=branch%3Amain) · [Linux wheel checks](CONTRIBUTING.md#linux-wheels)

<details>
<summary>Build from source</summary>

From a checkout with a Rust toolchain and a native linker, run `python -m pip install .` for the Python library and CLI. For a standalone Rust executable, run `cargo install --path . --locked`.

</details>

For a problem in `t`, use `Verifier(variable="t")` in Python or `verimath --variable t "t <= 1" "t in (0,1]"` in the terminal. This example returns `not_equivalent` because zero satisfies only the first answer. [Variable semantics and examples](docs/python.md#declaring-the-problems-variable)

For a multiple-choice exam, declare the question's option labels. For example, `Verifier(choices="ABCD").verify("B", "(C)").equivalent` returns `False`. A response of `B or C` stays ungraded. [Python and CLI examples](docs/python.md#grading-multiple-choice-questions) · [Results on real model answers](benchmarks/choices.md)

## Grade a dataset

Download the four-question example into your working directory. Each question carries its own answer key and can declare a variable or a set of option labels. [Download answers.jsonl](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.14/answers.jsonl)

~~~sh
python -m verimath batch --completion answers.jsonl > verdicts.jsonl
~~~

The four-row example produces two matches, one mismatch and one ambiguous response. Output rows preserve input order and IDs. A summary on stderr counts each outcome. Omit the filename to stream questions from another program. [File format and review workflow](docs/cli.md) · [Throughput measurements](benchmarks/jsonl.md) · [Watch the CLI, tests and benchmark](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.14/verimath-rc14-verification.mp4)

To inspect the ambiguous answer in the example, open its original row. The command prints the reason and marks the relevant part of the answer.

~~~sh
python -m verimath explain --completion --line 4 answers.jsonl
~~~

~~~text
JSONL line 4 (id "exam-18")
[unsupported_expression] expected one uppercase option label
  --> actual:1:1 (byte 0)
1 | A or C
  | ^
~~~

In Python, pass the original operand to `result.explain(actual=completion)`. [Inspecting a verdict](docs/cli.md#inspect-one-row) · [Diagnostic coverage and timings](benchmarks/diagnostics.md)

## Source build features

Install from a checkout to use these features. The released-wheel quick start above uses RC14.

| Task | Entry point |
| --- | --- |
| Grade exact geometry answers containing π | `verify("pi/4", "π/4").equivalent` returns `True`. [Examples and limits](docs/python.md#grading-answers-with-π) |
| Show where two solution sets differ | `verimath explain --variable t "t < 2" "t <= 2"` displays the distinguishing value. [Use it from Python](docs/python.md#finding-a-counterexample) |
| Mix question types in one training batch | `make_reward_from_columns()` reads each question’s rubric. [Trainer example and benchmark](benchmarks/mixed-rewards.md) |
| Grade a percent or a probability | `Verifier(unit="ratio")` accepts `20%` for `0.2`. Use `unit="percent"` when a bare `20` means 20%. [Examples](docs/python.md#grading-percentages-and-ratios) |
| Grade a duration, length, mass or volume | `Verifier(unit="min")` accepts `3/4 h` against a key of `45`. [Supported units](docs/python.md#grading-physical-quantities) |
| Accept a stated numerical tolerance | `Verifier(abs_tol="0.00005")` accepts `4-2sqrt(3)-pi/6` against the rounded key `0.0123`. [Boundary examples](docs/python.md#grading-with-an-absolute-tolerance) |

## Repeated grading

~~~python
from verimath import Verifier

v = Verifier(workers=4, completion=True)
ref = v.prepare("(x+1)^2")
r = ref.verify(r"My final answer is \boxed{x^2+2*x+1}.")
assert r.equivalent is True

results = v.verify_batch([("1/2", ".5"), ("1", "1/0")])
assert [r.equivalent for r in results] == [True, None]

assert v.prepare("x!=2").compare(v.prepare("2!=x")).equivalent
~~~

Strict mode reads the whole answer. Completion mode also accepts a declared final answer or a terminal box. It abstains on recognized rejections such as `Do not submit \boxed{3}.` and on competing final declarations. It relies on the writer using the box to submit an answer. Expected answers always use strict mode.

When you control the prompt, ask the model to end its response with exactly one line of the form `Final answer: <expression>`. Then use `Verifier(extraction="final_line")` or `make_reward(extraction="final_line")`. Work above that line can contain intermediate boxes. [Extraction rules and examples](docs/python.md#grading-a-final-answer-line) · [Field and controlled results](benchmarks/extraction.md)

~~~sh
python -m verimath --final-line "sqrt(8)" "Final answer: 2sqrt(2)"
~~~

Use the status to distinguish mathematical decisions, ambiguity and operational failures. Python's result object disallows implicit truth testing. A failed explicit preparation or rejected batch raises VerificationError with a structured result on its result attribute. Within an admitted batch, ordinary operand failures occupy their own positions.

| Inputs or condition | Handling |
| --- | --- |
| Integers, finite decimals, rational arithmetic | Exact reduced fractions |
| Polynomials with nonnegative integer powers and explicit multiplication | Coefficient identity over all real x |
| Equations, order comparisons, disequalities and chains with affine differences | Equality of real solution sets |
| Comparisons involving absolute values of affine expressions | Exact intervals, disconnected regions and isolated points |
| Division by zero or a scalar paired with a predicate | Inconclusive |
| Variable divisors, undeclared variables, general functions and nested collections | Outside the fragment |
| Square roots | Finite sums and products of square roots of nonnegative rational constants |
| Malformed syntax, work/size exhaustion, deadline, cancellation and engine failure | Distinct diagnostic statuses |

The Rust API exposes the same verifier and prepared references. It additionally accepts a cooperative cancellation flag.

For interval notation, `verify("|x| <= 1", "x in [-1,1]").equivalent` returns `True`. It can compare disconnected unions, and keeps a bare `(1,2)` ungraded because it could be an ordered pair. [Interval semantics](docs/semantics.md#interval-answers) · [RC7 field evaluation](benchmarks/rc7.md)

~~~rust
use verimath::{Status, verify};

let result = verify("0 <= x != 0", "x > 0");
assert_eq!(result.status, Status::Equivalent);
~~~

With the released wheel, `verify("1/(sqrt(3)-sqrt(2))", "sqrt(3)+sqrt(2)").equivalent` returns `True`. A finite decimal approximation to `sqrt(2)` returns `False`. [Mathematical scope](docs/semantics.md#exact-square-root-constants) · [Field results and benchmarks](benchmarks/radicals.md)

The released wheel also accepts the answer type supplied by a question. `Verifier(answer_type="tuple")` distinguishes `(1,2)` from `(2,1)`. Under `answer_type="set"`, `{1,2}` and `{2,1}` agree. Under `answer_type="interval"`, `(0,1)` agrees with `0<x<1`. [Python examples](docs/python.md#declaring-the-answer-type) · [Benchmark and reviewed examples](benchmarks/answer-types.md)

## Use in evaluation

### veRL

With veRL 0.9.1, point the reward manager at the example callback to grade rollouts with the public RC14 wheel. Each score carries its verdict, including whether an explicit fallback supplied the reward. [Configure veRL and run the CPU check](docs/verl.md)

### Inspect AI

With a source build from RC21 or later, add math grades to an existing Inspect AI log in one command. Incorrect answers count toward accuracy. Unsupported submissions stay visible as unscored samples.

~~~sh
inspect score original.eval --scorer verimath/math_answer --model mockllm/model --action append --output-file graded.eval
~~~

[Install the optional scorer and try a three-answer log](docs/inspect.md) · [Timings on 24 reviewed OpenR1 answers](benchmarks/inspect-saved-eval.md)

### TRL

The wheel includes a reward function for TRL. Pass it to `GRPOTrainer(reward_funcs=...)` and add a `ground_truth` column to your dataset. Try the callback directly with the same inputs the trainer supplies.

~~~python
from verimath.trl import make_reward

reward = make_reward()
assert reward(completions=["0.5", "2", "x/x"], ground_truth=["1/2"] * 3) == [1.0, 0.0, None]
~~~

The callback accepts text and conversational completions, preserves rollout order, and splits large batches within the verifier's byte and pair limits. The default policy raises on invalid references and operational failures. Supply `on_ungraded` to choose another mapping. [Reward example](examples/trl_reward.py)

In a one-step CPU run with TRL 1.19.0, a single reward function and group centering, the correct and incorrect answers received advantages of +0.5 and −0.5. The undefined answer received zero advantage. The smoke test builds a tiny model locally and supplies fixed completions to exercise reward handling and the optimizer. [Runnable trainer example](examples/trl_cpu_smoke.py) · [Reproduction commands](CONTRIBUTING.md)

## Field results

On 64 first-generation OpenR1 responses sampled across the default training split, both the released RC14 wheel and the RC18 build decided 25. All 25 decisions agreed with the prior review, including its one labelled mismatch. The other 39 comprised 11 known matches and 28 pairs without a correctness label. The verifier used option labels when the question supplied them. [Results and sampling limits](benchmarks/README.md#stratified-openr1-review)

In a separate OpenR1 sample, RC6 accepted all 12 reviewed integer matches and rejected all 12 reviewed mismatches. Five further rows needed a multipart or multiple-choice interpretation. We kept those rows in the report and withheld their correctness labels. [RC6 measurements, labels and reproduction commands](benchmarks/rc6.md)

- [Python API and diagnostics](docs/python.md)
- [Mathematical semantics and extraction](docs/semantics.md)
- [Execution model, concurrency and limits](docs/architecture.md)
- [Measurements and reproduction commands](benchmarks/README.md)
- [Upstream validation and naming research](research/validation.md)
- [Development state and release gates](docs/state.md)
- [Contribution and fuzzing guide](CONTRIBUTING.md)

Apache-2.0. See [LICENSE](LICENSE).
