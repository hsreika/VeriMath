# VeriMath

VeriMath compares mathematical answers over the real line. Give it two exact polynomials in x or two relation chains involving affine expressions and their absolute values. It returns a decision, the reason for that decision and, when available, a counterexample. It can also tell a reward function when an answer could not be graded.

~~~python
from verimath import verify

assert verify(expected=r"\frac{1}{2}", actual="0.5").equivalent
assert verify("1 < x < 3", "3 > x > 1").equivalent
assert verify("|2*x-1| <= 3", "-1 <= x <= 2").equivalent
assert verify("x < 2", "x <= 2").equivalent is False
assert verify("x/x", "1").status == "unsupported_expression"
~~~

## Install the local candidate

With a Rust toolchain, a native linker and GIL-enabled CPython 3.10 or later, run these commands from the checkout. The wheel has no Python runtime dependencies.

~~~sh
python -m pip install .
cargo install --path . --locked
verimath "x+1" "x-1"
~~~

The CLI prints a JSON verdict. Exit code 0 means equivalent, 1 means different, and 2 indicates an undecided result or invalid invocation. Local x86_64 wheels cover Windows and Linux. On Linux, use the manylinux wheel for glibc or the musllinux wheel for musl. The working name is provisional.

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

Strict mode reads the whole answer. Completion mode also accepts one terminal box, optionally following a closed leading reasoning block. Several boxes in the final text or a box around one factor of a product produce an inconclusive result when the surrounding operation is explicit. Expected answers always use strict mode.

Use the status to distinguish mathematical decisions, ambiguity and operational failures. Python's result object disallows implicit truth testing. A failed explicit preparation or rejected batch raises VerificationError with a structured result on its result attribute. Within an admitted batch, ordinary operand failures occupy their own positions.

| Inputs or condition | Handling |
| --- | --- |
| Integers, finite decimals, rational arithmetic | Exact reduced fractions |
| Polynomials with nonnegative integer powers and explicit multiplication | Coefficient identity over all real x |
| Equations, order comparisons, disequalities and chains with affine differences | Equality of real solution sets |
| Comparisons involving absolute values of affine expressions | Exact intervals, disconnected regions and isolated points |
| Division by zero or a scalar paired with a predicate | Inconclusive |
| Variable divisors, other variables, radicals, general functions, literal sets/intervals and tuples | Outside the fragment |
| Malformed syntax, work/size exhaustion, deadline, cancellation and engine failure | Distinct diagnostic statuses |

The Rust API exposes the same verifier and prepared references. It additionally accepts a cooperative cancellation flag.

~~~rust
use verimath::{Status, verify};

let result = verify("0 <= x != 0", "x > 0");
assert_eq!(result.status, Status::Equivalent);
~~~

## Use in evaluation

Pass `make_reward()` to TRL as a reward function and include a `ground_truth` column in the dataset. The callback accepts plain and conversational completions. Its default policy returns 1.0 or 0.0 for mathematical decisions, returns `None` for ungraded candidates and raises on reference or operational failures. Supply `on_ungraded` to choose another mapping. [Reward example](examples/trl_reward.py)

In a one-step CPU run with TRL 1.19.0, a single reward function and group centering, the correct and incorrect answers received advantages of +0.5 and −0.5. The undefined answer received zero advantage. The smoke test builds a tiny model locally and supplies fixed completions to exercise reward handling and the optimizer. [Runnable trainer example](examples/trl_cpu_smoke.py) · [Reproduction commands](CONTRIBUTING.md)

VeriMath decided 20 of 64 first-generation responses sampled across OpenR1's default training split. An independent answer-pair review agreed with all 20 decisions and identified 16 additional matching answers on which VeriMath abstained. Only one reviewed pair was a mismatch. [Field measurements and limitations](benchmarks/README.md)

- [Mathematical semantics and extraction](docs/semantics.md)
- [Execution model, concurrency and limits](docs/architecture.md)
- [Measurements and reproduction commands](benchmarks/README.md)
- [Upstream validation and naming research](research/validation.md)
- [Development state and release gates](docs/state.md)
- [Contribution and fuzzing guide](CONTRIBUTING.md)

Apache-2.0. See [LICENSE](LICENSE).
