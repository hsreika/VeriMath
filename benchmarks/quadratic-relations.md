# Real quadratic equations and inequalities

This benchmark records commit `6c1631e`, which introduced quadratics with rational boundaries. A later development change handles irrational boundaries. [Follow-up benchmark](quadratic-boundaries.md)

The development engine at that commit can compare an expanded quadratic condition with an interval, a chain or another condition over the reals. For example, `2x² − x − 1 ≤ 0` holds from −½ to 1 inclusive. A submission that omits −½ receives a mismatch with that exact endpoint as its counterexample. The following example uses the installed development package. [CLI recording](../examples/quadratic-relations.cast) · [Mathematical contract](../docs/semantics.md)

~~~sh
python -m verimath explain --answer-type interval '2x^2-x-1<=0' '(-1/2,1]'
~~~

The solver computes the discriminant of the normalized difference. With a negative discriminant the quadratic has the sign of its leading coefficient everywhere. A zero discriminant gives one root and the same sign on both sides. For a positive discriminant, the numerator and denominator of its reduced fraction must both be perfect squares. Each simple root reverses the sign. This covers strict and inclusive inequalities, equality and inequality of values, and chains containing several such comparisons. The engine abstains on irrational real boundaries, variable denominators or exhausted resource limits. An independent property test compares expanded predicates against SymPy solution sets and substitutes each counterexample into the original factored polynomial. [Tests](../tests/test_relation_oracle.py) · [SymPy polynomial inequality solver](https://docs.sympy.org/latest/modules/solvers/inequalities.html#sympy.solvers.inequalities.solve_poly_inequality)

## Focused benchmark

| Installed engine | Correct / 68 | Abstained | False accepts / rejects | Median / p95 per pair | Pairs/s | Peak process MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| VeriMath v0.1.1 | 0 | 68 | 0 / 0 | 4.5 / 6.8 µs | 226,969 | 27.50 |
| VeriMath development | 68 | 0 | 0 / 0 | 13.8 / 18.1 µs | 71,753 | 27.58 |
| Math-Verify 0.9.0 | 68 | 0 | 0 / 0 | 9.24 / 17.11 ms | 110 | 72.97 |

The 68 TeX pairs have 34 equal and 34 unequal solution sets. Polynomial expansion and complementary comparisons supply the labels. Four controls change only the inclusion of a root. The inputs cover both leading signs, distinct and repeated roots, and a strictly positive polynomial. Each engine ran in its own CPython 3.12.16 process on the same Windows machine, with one warm-up and three timed sweeps. VeriMath disabled the reference cache. Math-Verify parsed dollar-delimited TeX with string fallback disabled. The published wheel's timing measures abstentions. These timings apply to this short workload. [Driver](quadratic_relations.py) · [Machine-readable measurements and binary hashes](quadratic-relations-results.json)

## What changed on original model responses

We screened every key on OpenR1 development shards 0 and 1, 22,514 question rows. The selector used the published wheel's diagnostic for a non-affine relation difference. Eight keys met that rule. The replay used all 16 original generations attached to those keys. The published wheel abstained on all 16. The development engine matched four responses from two questions. The other 12 still required review. Two questions had model answers consisting of choice letters despite equation-valued keys. Higher-degree equations, an irrational-root equation and a multipart response also remained outside this check. This feature-selected sample supplies no estimate of whole-dataset coverage. [Selection, row numbers and response hashes](quadratic-relations-results.json)

| Shard / row | Independent check of the new matches | Generations matched |
| --- | --- | ---: |
| 1 / 1458 | The original roots have sum 9/2 and product 4. Their squared difference is (9/2)² − 16 = 17/4. The requested roots are 2/9 and 17/4, so multiplying (9x − 2)(4x − 17) gives 36x² − 161x + 34. | 2 |
| 1 / 4814 | Let r and s be the distinct integer roots of the fourth equation. Neither order produces a fifth equation with two distinct real roots, so r² ≤ 4s and s² ≤ 4r. Thus both lie in 0 through 4. Checking the ten unordered distinct pairs leaves only 1 and 2. Reversing each step takes the coefficients (p,q) to (−p−q,pq). Starting at (−3,2) gives (1,−6), (5,−6) and finally (1,−30), the coefficients of the submitted x² + x − 30 = 0. | 2 |

## Reproduce

Install the v0.1.1 wheel in a separate environment. Install PyArrow 26.0.1 and psutil 7.2.2 in both environments. Build this checkout in the active environment with `maturin develop --release --locked`. Install Math-Verify 0.9.0, latex2sympy2-extended 1.11.0 and SymPy 1.14.0 there. The script validates both shard hashes and records each selected response hash. [Pinned OpenR1 files](stable.md#openr1-all-questions-and-generations)

~~~sh
python benchmarks/quadratic_relations.py data/openr1/all --baseline-python /path/to/published/python --output quadratic-relations-results.json
~~~
