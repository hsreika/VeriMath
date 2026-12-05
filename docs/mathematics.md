# Supported mathematics

The table describes the frozen v0.2.0 candidate. Use the question’s declared answer type when notation alone cannot determine its meaning. Unsupported inputs, conflicting conclusions and exhausted budgets produce structured review verdicts.

| Domain | Supported comparison | Boundary and evidence |
| --- | --- | --- |
| Numbers and radicals | Exact rational coefficients, selected real square, cube and fourth roots, bounded rational exponents | Principal real values and reduced denominators matter. [Radicals](../benchmarks/radicals.md) |
| Algebra | Coefficient comparison of declared univariate and multivariate polynomials, checked products of linear factors | General symbolic factorization is outside the contract. [Polynomials](../benchmarks/named-polynomials.md) · [Multiple variables](../benchmarks/multivariate.md) |
| Rational functions | Reduced expression plus the excluded real inputs under the rational-function rule | Cancellation preserves poles and explicitly excluded points. [Domain examples](../benchmarks/rational-functions.md) |
| Equations and inequalities | Supported affine and quadratic predicates, intervals and exact quadratic boundaries | Arbitrary nonlinear systems require review. [Quadratic relations](../benchmarks/quadratic-relations.md) · [Endpoints](../benchmarks/quadratic-boundaries.md) |
| Exact functions | Selected principal inverse angles, trigonometric special values, real logarithms and supported exponential expressions | Base, branch and recognized forms constrain the comparison. [Inverse angles](../benchmarks/inverse-trig.md) · [Logarithms](../benchmarks/logarithms.md) · [Exponentials](../benchmarks/exponential-values.md) |
| Complex values | Exact real and imaginary components, selected principal roots and conjugation | Use an explicit complex rubric. [Complex numbers](../benchmarks/complex-numbers.md) |
| Sets and structured answers | Finite sets, ordered tuples, sets of tuples, named assignments and periodic sets with explicit integer indices | Field identity, tuple order, domain and completeness can affect the verdict. [Assignments](../benchmarks/assignments.md) · [Periodic sets](../benchmarks/periodic.md) |
| Linear algebra | Bounded exact matrix operations and question-specified rational system keys | Matrix shape and declared coordinate order matter. [Matrices](../benchmarks/matrices.md) · [Systems](../benchmarks/named-systems.md) |
| Measurements | Supported explicit units, exact conversions and question-specified tolerance | Unmarked values can require a rubric. [Physical units](../benchmarks/measured-quantities.md) · [Marked angles](../benchmarks/marked-angles.md) |

## Limits

VeriMath verifies supported representations of final answers. It does not grade arbitrary proofs, infer unstated physical units or solve general calculus problems. A stored answer can itself be incomplete or wrong. [Full grammar, extraction rules and resource controls](semantics.md) · [Frozen evaluation](../benchmarks/release-020.md)
