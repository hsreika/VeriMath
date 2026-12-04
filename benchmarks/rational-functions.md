# Rational functions with excluded inputs

The v0.2 development branch can grade two written expressions as partial functions of one real variable. Choose this rubric when a simplification must preserve the original domain. For example, cancelling x from x/x gives the value 1 wherever x is nonzero. Comparing x/x with the constant 1 returns a mismatch with the witness `x = 0`. In contrast, x²+1 is positive for every real x, so (x²+1)/(x²+1) equals the constant 1 everywhere. [Recorded CLI session](../examples/rational-functions.cast)

~~~python
from verimath import Verifier

grade = Verifier(answer_type="rational_function")
assert grade.verify("x/x", "1").witness == "x = 0"
assert grade.verify("(x^2+1)/(x^2+1)", "1").equivalent is True
assert grade.verify("1", "1/(x-x)").equivalent is None
~~~

In Rust use `Verifier::with_rubric` with `Rubric { answer_type: Some("rational_function"), ..Default::default() }`. JavaScript accepts `createVerifier({ answerType: "rational_function" })`. In the development browser checker select **Rational function**. All four interfaces accept the same reviewed cases. [JSON Lines examples](../examples/rational-functions.jsonl) · [Native Rust example](../tests/contract.rs)

## What the rule checks

The engine reduces the numerator and denominator to coprime polynomials with rational coefficients. It records the exclusions of both operands before cancelling anything. Division also excludes the zeros of the divisor's numerator. This preserves restrictions through nested reciprocals, multiplication by zero and integer powers, including exponent zero. A divisor that vanishes identically gives an inconclusive result.

The exclusion polynomial is square-free. When two reduced formulas agree, a polynomial GCD removes common excluded factors. A Sturm sequence then tests whether either remaining polynomial has a real root. This detects holes such as ±√2 and permits factors whose roots are all nonreal. Coefficient size, intermediate degree and work are bounded by the verifier's configured limits. Equations, user-specified intervals of definition and expressions involving multiple variables require different rules. Use explicit multiplication such as `x*(x+1)`. [Implementation](../src/rational_function.rs) · [Independent SymPy real-root checks](../tests/test_rational_functions.py)

## Focused benchmark

The 32 labelled LaTeX pairs comprise 16 equal and 16 unequal partial functions. They cover nested reciprocals, changed values, shared holes, differing irrational holes and denominators positive on the entire real line. Each mode ran in a fresh Python process with one warm-up and three timed sweeps of the same pairs. Times include parsing both expressions. VeriMath used one worker and disabled its reference cache. Memory is peak process working set, including the interpreter. [Driver](rational_functions.py) · [Machine, versions, timings and input hashes](rational-functions-results.json)

| Mode | Correct / 32 | False acceptances | False rejections | Abstentions | Median / p95 per pair | Pairs/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Development, default rubric | 0 | 0 | 0 | 32 | 6.0 / 23.6 µs | 133,891 | 27.76 |
| Development, rational-function rubric | 32 | 0 | 0 | 0 | 18.7 / 60.9 µs | 35,967 | 27.81 |
| Math-Verify 0.9.0, standard LaTeX parser and verifier | 20 | 12 | 0 | 0 | 4,078 / 18,466 µs | 173 | 71.13 |

The 12 Math-Verify acceptances concern pairs with equal reduced formulas and different domains. The table scores the identical-real-domain contract. Its timings and decisions describe this deliberately selected workload.

## OpenR1 development sample

From the first 4,096 questions of each of development shards 0 and 1, we selected every reference that triggered the default diagnostic for division by a nonconstant. Seven references matched, with 14 complete generations. Applying the explicit rule to all 14 as an experiment gave seven matches to stored keys, four unsupported references, two inconclusive submissions and one submission that failed to parse. The default rule abstained on all 14. These counts measure grading against the supplied key. [Revision, selectors and individual response hashes](rational-functions-results.json)

Checking the original questions changes the interpretation of the seven matches.

| Shard / row | Matches to key | Domain review |
| --- | ---: | --- |
| 0 / 2806 | 2 | x(x−4)/(x−4)² and the stored x/(x−4) both exclude 4. Both final boxes preserve the domain. |
| 1 / 945 | 2 | The question's fractional powers exclude 0. The two original denominators also exclude 2 and 1. Taking the reciprocal excludes 1/2. The stored formula and both final boxes encode only the last exclusion. |
| 1 / 1309 | 2 | (1−2/(x−1)) times (x²−x)/(x−3)² excludes 1 and 3. The stored x/(x−3) and both final boxes omit the exclusion at 1. |
| 1 / 2391 | 1 | The function simplifies to x²/2−2−8/(x²−4). Its derivative x+16x/(x²−4)² and the matched final box both exclude ±2. The other submission uses variable–parenthesis juxtaposition and went to review. |

These reviews concern the extracted final expression. A task that accepts simplification on an implicitly inherited domain would need to state that convention. When identical domains matter, a reference written from the original expression preserves restrictions the stored key can lose. The held-out evaluation data played no part in selection or development.

## Reproduce

From the development checkout, install the pinned benchmark requirements and PyArrow 26.0.1 into the active environment. Build the checkout with `maturin develop --release --locked`. Supply the directory containing the first two pinned parquet shards. The driver checks their SHA-256 digests before reading the samples. [Requirements](requirements.txt) · [Dataset acquisition](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m pytest -q tests/test_rational_functions.py
python -m verimath check-labels examples/rational-functions.jsonl
python benchmarks/rational_functions.py --data data/openr1/all --output rational-functions-results.json
~~~
