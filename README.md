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

The CLI prints a JSON verdict. Exit code 0 means equivalent, 1 means different, and 2 indicates an undecided result or invalid invocation. A locally built Windows wheel can be installed directly with pip. The working name is provisional.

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

Strict mode reads the whole answer. Completion mode also accepts one terminal box, optionally following a closed leading reasoning block. Several boxes in the final text produce an inconclusive result. Expected answers always use strict mode.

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

The [TRL reward example](examples/trl_reward.py) accepts plain and conversational completions and a ground_truth column. Pass make_reward() as a reward function. It returns 1.0 or 0.0 for mathematical decisions. Its default policy returns None for ungraded candidates and raises on reference or operational failures. Supply on_ungraded to choose another mapping. TRL treats None as a missing contribution from that reward function. A training pipeline must decide how to handle samples with no applicable rewards.

On the first generation of 24 consecutive OpenR1 training rows, this fragment decided seven. It is suited to tasks whose expected answer types match the grammar. The [coverage sample](benchmarks/openr1-results.json) records each input hash and outcome.

- [Mathematical semantics and extraction](docs/semantics.md)
- [Execution model, concurrency and limits](docs/architecture.md)
- [Measurements and reproduction commands](benchmarks/README.md)
- [Upstream validation and naming research](research/validation.md)
- [Development state and release gates](docs/state.md)
- [Contribution and fuzzing guide](CONTRIBUTING.md)

Apache-2.0. See [LICENSE](LICENSE).
