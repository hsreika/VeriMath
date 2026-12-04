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

The exclusion polynomial is square-free. When two reduced formulas agree, a polynomial GCD removes common excluded factors. A Sturm sequence then tests whether either remaining polynomial has a real root. This detects holes such as ±√2 and permits factors whose roots are all nonreal. Coefficient size, intermediate degree and work are bounded by the verifier's configured limits. Equations, interval restrictions and expressions involving multiple variables require different rules. The declared variable can multiply a parenthesized factor, as in `x(x+1)`. An earlier slash in the same product makes juxtaposition ambiguous. Use `(1/x)*(x+1)` or `1/(x*(x+1))` to specify the intended denominator. [Implementation](../src/rational_function.rs) · [Independent SymPy real-root checks](../tests/test_rational_functions.py)

## Writing domain restrictions

After the expression, use a comma or semicolon followed by a condition of the form `p != q`. Both sides can be rational expressions in the declared variable. The condition admits exactly the inputs where both sides are defined and have different values. Conditions separated by commas or semicolons must all hold. For example, `1, 1/x != 0` excludes zero, and `1, x² != 2` in plain-text input is written `1, x^2 != 2`. A condition such as `x != x` leaves no inputs and goes to review. Unicode ≠ and the TeX commands `\ne` and `\neq` are accepted. [Run the labelled examples](../examples/rational-functions.jsonl)

~~~python
from verimath import Verifier

grade = Verifier(answer_type="rational_function", completion=True)
original = "(1-2/(x-1))*((x^2-x)/(x^2-6*x+9))"
assert grade.verify(original, r"Final: \boxed{\frac{x}{x-3},\quad x\ne 1}.").equivalent is True
assert grade.verify(original, "x/(x-3)").equivalent is False
~~~

Put the complete expression and its restrictions inside the final box or marked answer. If the box has an attached qualifier such as “For x ≠ 1, the final answer is …”, extraction can return a review with a source offset. Open intervals, prose conditions inside a formula and chained disequalities such as `x != 1 != 2` also go to review. [Recorded examples](../examples/rational-restrictions.cast)

## Focused benchmark

At development commit `59e180d`, the 32 labelled LaTeX pairs comprised 16 equal and 16 unequal partial functions. They cover nested reciprocals, changed values, shared holes, differing irrational holes and denominators positive on the entire real line. Each mode ran in a fresh Python process with one warm-up and three timed sweeps of the same pairs. Times include parsing both expressions. VeriMath used one worker and disabled its reference cache. Memory is peak process working set, including the interpreter. [Driver](rational_functions.py) · [Machine, versions, timings and input hashes](rational-functions-results.json)

| Mode | Correct / 32 | False acceptances | False rejections | Abstentions | Median / p95 per pair | Pairs/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Development, default rubric | 0 | 0 | 0 | 32 | 6.0 / 23.6 µs | 133,891 | 27.76 |
| Development, rational-function rubric | 32 | 0 | 0 | 0 | 18.7 / 60.9 µs | 35,967 | 27.81 |
| Math-Verify 0.9.0, standard LaTeX parser and verifier | 20 | 12 | 0 | 0 | 4,078 / 18,466 µs | 173 | 71.13 |

The 12 Math-Verify acceptances concern pairs with equal reduced formulas and different domains. The table scores the identical-real-domain contract. Its timings and decisions describe this deliberately selected workload.

### Explicit restrictions and variable products

A second 32-pair challenge uses 16 equal and 16 unequal partial functions. It checks whether a simplified expression states the correct hole, whether a reciprocal inside a condition retains its pole, whether two conditions exclude the same irrational points, and whether an adjacent variable and parenthesis give the correct polynomial. Each template uses four different integer shifts. The timing method is the same as above. [Results and fingerprints](rational-restrictions-results.json)

| Mode | Correct / 32 | False acceptances | False rejections | Abstentions | Median / p95 per pair | Pairs/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous rational-function rubric, `59e180d` | 0 | 0 | 0 | 32 | 8.9 / 18.4 µs | 97,620 | 28.13 |
| Updated rational-function rubric | 32 | 0 | 0 | 0 | 13.6 / 47 µs | 54,570 | 28.12 |
| Default rubric | 0 | 0 | 0 | 32 | 5.25 / 8.9 µs | 177,778 | 28.22 |
| Math-Verify 0.9.0 | 20 | 0 | 12 | 0 | 6,430.3 / 8,647.3 µs | 170 | 71.14 |

The Math-Verify comparison uses its standard parser and verifier. The labels require identical real domains and include the written restrictions as part of each answer.

## OpenR1 development sample

From the first 4,096 questions of each of development shards 0 and 1, we selected every reference that triggered the default diagnostic for division by a nonconstant. Seven references matched, with 14 complete generations. At `59e180d`, applying the explicit rule to all 14 as an experiment gave seven matches to stored keys, four unsupported references, two inconclusive submissions and one submission that failed to parse. The default rule abstained on all 14. These counts measure grading against the supplied key. [Revision, selectors and individual response hashes](rational-functions-results.json)

Checking the original questions changes the interpretation of the seven matches.

| Shard / row | Matches to key | Domain review |
| --- | ---: | --- |
| 0 / 2806 | 2 | x(x−4)/(x−4)² and the stored x/(x−4) both exclude 4. Both final boxes preserve the domain. |
| 1 / 945 | 2 | The question's fractional powers exclude 0. The two original denominators also exclude 2 and 1. Taking the reciprocal excludes 1/2. The stored formula and both final boxes encode only the last exclusion. |
| 1 / 1309 | 2 | (1−2/(x−1)) times (x²−x)/(x−3)² excludes 1 and 3. The stored x/(x−3) and both final boxes omit the exclusion at 1. |
| 1 / 2391 | 1 | The function simplifies to x²/2−2−8/(x²−4). Its derivative x+16x/(x²−4)² and the matched final box both exclude ±2. The other submission uses variable–parenthesis juxtaposition and went to review. |

These reviews concern the extracted final expression. A task that accepts simplification on an implicitly inherited domain would need to state that convention. When identical domains matter, a reference written from the original expression preserves restrictions the stored key can lose. The held-out evaluation data played no part in selection or development.

Replaying the same 14 generations after adding restrictions and variable products changed one verdict. Shard 1 row 2391's first submission wrote the derivative as x(x⁴−8x²+32)/(x²−4)². Expanding its numerator gives x(x²−4)²+16x. Both the derivative and the submission exclude ±2. This brought agreement with the stored keys to eight, with six abstentions. On those eight submissions, grading against independently derived references that preserve the original questions’ domains gave four matches and four mismatches. The four mismatches came from rows 945 and 1309. This sample measures a specific notation and domain policy. [Changed verdict, input hashes and reviewed references](rational-restrictions-results.json)

## Reproduce

To reproduce the first report, use commit `59e180d7e796667ab7859073ab9ce354de3ba53d`. For the second report, also build that commit in a separate environment with psutil 7.2.2 for the previous-rubric controls. From the checkout being measured, install the pinned benchmark requirements and PyArrow 26.0.1 into the active environment. Build the checkout with `maturin develop --release --locked`. Supply the directory containing the first two pinned parquet shards. The driver checks their SHA-256 digests before reading the samples. [Requirements](requirements.txt) · [Dataset acquisition](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m pytest -q tests/test_rational_functions.py
python -m verimath check-labels examples/rational-functions.jsonl
python benchmarks/rational_functions.py --data data/openr1/all --output rational-functions-results.json
python benchmarks/rational_functions.py --restrictions --data data/openr1/all --previous-python /path/to/previous/python --output rational-restrictions-results.json
~~~
