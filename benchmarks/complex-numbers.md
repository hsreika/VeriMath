# Exact complex-number answers

On the v0.2 development branch, select `answer_type="complex"` when the question asks for one complex value. The verifier compares the real and imaginary components independently. For example, `2-i` and `-2+i` both square to `3-4i`. Only `2-i` is its principal square root. [Recorded CLI session](../examples/complex.cast)

~~~python
from verimath import Verifier

grade = Verifier(answer_type="complex")
assert grade.verify("2-i", "sqrt(3-4i)").equivalent is True
assert grade.verify("-2+i", "sqrt(3-4i)").equivalent is False
assert grade.verify("0", "1/(1+i^2)").equivalent is None
~~~

Use `--answer-type complex` with either CLI, `createVerifier({ answerType: "complex" })` in JavaScript, or `Verifier::with_rubric` with `answer_type: Some("complex")` in Rust. In the development playground, load **A principal complex square root**. The default real grader still accepts `variable="i"` when a question explicitly uses that letter for a real variable. Prepared keys preserve their grading domain. [Shared CLI examples](../examples/complex.jsonl)

## Meaning and limits

- The imaginary unit can be written as `i`, `ⅈ` or `\mathrm{i}`. Components may contain supported exact rationals, radicals and powers of π. Parenthesize a denominator containing several terms. The spelling `1/2i` goes to review because the intended grouping is ambiguous.
- Addition, subtraction, multiplication, division and signed integer powers use exact Cartesian arithmetic. Conjugation accepts `conj(1+i)`, `\overline{1+i}` or `\bar{1+i}`. Use `abs(3-4i)` or `|3-4i|` for the modulus. Value equality does not enforce a required trigonometric or exponential presentation.
- Division checks the squared modulus of the divisor. A zero divisor and zero raised to the zero power give an undecided result. Each component uses the existing 32-term exact constant limit, coefficient-bit limit and work budget. Intermediate expressions can exhaust those limits before simplifying.
- The principal square root has positive real part, or nonnegative imaginary part when its real part is zero. VeriMath evaluates it when it can establish the sign of the imaginary component and represent the required real roots exactly. For instance, `sqrt(i)` equals `(1+i)/sqrt(2)`. General nested radicals, principal cube roots of negative inputs, free complex variables, ordering relations, and lists of complex solutions fall outside this scalar rule.

The engine reuses its bounded real coefficient operations for both components. The independent checks use SymPy's Gaussian rational field for arithmetic and a sign condition for choosing the square root. [Implementation](../src/complex.rs) · [Generated tests](../tests/test_complex.py) · [NIST complex-number definitions](https://dlmf.nist.gov/1.9.i) · [SymPy domains](https://docs.sympy.org/latest/modules/polys/domainsref.html)

## Small reproduction benchmark

The 48 constructed comparisons contain 24 equal pairs and 24 differences. They cover sums, differences, products, quotients, conjugates, inverse powers, principal square roots and moduli. Each near miss changes the imaginary part by exactly 1/7. Both engines receive expressions as TeX. All three configurations returned a decision on every pair. [Inputs and timing program](complex_numbers.py) · [Machine-readable results](complex-results.json)

| Configuration | Correct / 48 | False accepts | False rejects | Median | p95 | Pairs/s | Peak process memory |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| VeriMath development, declared complex | 48 | 0 | 0 | 14.05 µs | 46.70 µs | 50,649 | 27.96 MiB |
| Math-Verify 0.9.0, lowercase `i` | 30 | 0 | 18 | 11.11 ms | 23.94 ms | 89.4 | 74.62 MiB |
| Math-Verify 0.9.0, translated imaginary unit | 45 | 0 | 3 | 4.33 ms | 11.45 ms | 194.1 | 74.05 MiB |

The stock parser returned a free symbol for lowercase `i` in `i^2`. The third run translates the isolated imaginary unit to uppercase `I` before calling the same parser and verifier. Its three false rejections were conjugates written with an overline. The same random seed, one warm-up and three timed sweeps were used per process on one Windows x86-64 machine. VeriMath used one worker and disabled the reference cache. Math-Verify used TeX extraction with string fallback disabled and its internal caches. Process memory includes the interpreter and imported packages. These measurements apply to repeated short expressions in this corpus.

## Development data

A spelling search found 23 keys containing an isolated letter `i` in the first 4,096 questions of pinned development shard 0. Reading the prompts identified nine questions asking for one determinate scalar value. Other hits included indices, loci, several requested answers, requirements on answer form or a parameterized formula. One question asks for both a modulus and a quotient but supplies only the quotient as its key. The minimum-modulus question at row 1708 also has a malformed key and a sign ambiguity. The engine received the nine selected keys exactly as stored.

Of 18 complete responses, the default grader abstained on all 18. The complex rubric accepted 16 and sent two to review. A separate TeX parser read the unique final box outside each response's reasoning block. All 18 boxed values matched the independently solved prompts. The two unresolved responses belong to the determinant question at row 3062. Its key is an assignment, `x=1+5i`, while the rubric expects a scalar. These are selected development cases. The figures establish neither population coverage nor a general accuracy rate.

| Shard row | Independent calculation | Expected value |
| ---: | --- | --- |
| 668 | Conjugate of (2−i)/(1+i) | (1+3i)/2 |
| 681 | Divide i²⁰²² by 2−i | (−2−i)/5 |
| 904 | Equate components in (a−2i)i=b−i, giving a=−1 and b=2 | −1+2i |
| 1740 | A real root b satisfies (b+2)²=0 and b+a=0 | 2−2i |
| 2065 | Conjugate of (1+2i)/i³ | −2−i |
| 2923 | Multiply (2+i)(1−3i) | 5−5i |
| 3062 | Expanding the determinant gives 14x−14−70i=0 | 1+5i |
| 3583 | Divide 1+2i by 1−i | (−1+3i)/2 |
| 3839 | Sum the binomial coefficients weighted by powers of i, giving ((1+i)⁸−1)/i | −15i |

## Reproduce

The first two checks exercise the rule without downloading a dataset. Add the pinned development shard to reproduce the natural-response audit. The report identifies the input revision, shard, generated corpus and local native build. [Dataset procedure](stable.md#openr1-all-questions-and-generations)

~~~sh
maturin develop --release --locked
python -m verimath check-labels examples/complex.jsonl
cargo test --locked -p verimath --test contract complex_scalars
python -m pip install sympy==1.14.0 math-verify==0.9.0 latex2sympy2-extended==1.11.0 lark==1.2.2 psutil==7.2.2 pyarrow==26.0.1
python benchmarks/complex_numbers.py --shard data/openr1/all/train-00000-of-00020.parquet --output complex-results.json
~~~
