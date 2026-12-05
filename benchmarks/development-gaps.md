# Where VeriMath v0.1.1 abstains on OpenR1

The published engine decided 215,427 of the 440,433 development generations. For the other **225,006**, we replayed the original key and response and classified the first diagnostic. The replay matched every stable status, diagnostic side and message count. The prior reference-key study covered 19 shards. This audit also includes 3,275 rows on shard 18 whose normalized prompts appear on those shards. It filters by prompt hash before materializing held-out answers for feature analysis. The program reads no upstream correctness labels. [Baseline and split](stable.md) · [Counts by side and family](openr1-v011-development-gaps.json) · [Replay program](openr1_gaps.py)

## What the 109,824 unknown-token results contain

In **89,431** cases the parser stopped on the key and in **20,393** it stopped on the submission. These are generations. A duplicated problem or several generations for one question can contribute more than once. The categories below use the first offending token at its original UTF-8 byte offset and local syntax. A recognizable spelling tells us where to investigate. It cannot establish the intended domain or the completeness of a key.

| First recognizable family | Development generations | Implication for grading |
| --- | ---: | --- |
| Single Latin letter of undetermined meaning | 47,643 | A letter can denote a parameter, a variable, a unit, a constant or a label. Require a declaration from the task. |
| Possible choice letter or named quantity | 21,249 | Inspect the question and its options before selecting a choice rubric. |
| Single letter followed by parentheses | 6,199 | Function application and implicit multiplication need different semantics. |
| Degree mark after a superscript | 4,174 | The existing degree/radian rubric handles explicit declarations. A bare number still needs a scale. |
| Trigonometric or hyperbolic function | 2,596 | Exact special angles can be evaluated with certified constants. General identities need domains and pole checks. |
| Logarithm or exponential | 1,905 | Specify bases and real-domain restrictions before adding simplifications. |
| Greek command | 1,777 | Preserve the symbol's identity and the declared role. |
| Percent sign or unit-like spelling | 895 | Read the requested quantity and unit from question metadata or a reviewed rubric. |

The remaining 23,386 include text wrappers, connectives, domains, discrete operations and unrecognized words or commands. The downloadable report discloses the full breakdown and leading raw tokens. A key can contain multiple obstacles. Only the first one is counted, so these figures do not predict marginal coverage from a feature. [Complete breakdown](openr1-v011-development-gaps.json)

A previous blind review of 64 development questions illustrates why missing mathematical content needs human review. Among the nine sampled keys that became parseable with one variable declaration, six omitted a condition or requested answer part. For one multi-part problem the key gave only the second expression. Another reported a single admissible period. The published locators, derivations and counterexamples let a reviewer challenge those judgments. Classifying all 109,824 as missing grammar would erase this distinction. [Question-level audit](openr1-reference-audit.md#what-a-question-level-review-found)

## What to develop first

| Work item | Development evidence | Engineering cost and correctness condition |
| --- | --- | --- |
| Explicit products and scalar notation | 2,428 implicit-product or denominator-scope diagnostics across key and submission. | Small. A braced numerator and denominator give a defensible boundary for a following root. Ungrouped slash notation stays ambiguous. [Implemented change and full replay](radicals.md#fractional-coefficients-on-square-roots) |
| Angle units and exact special angles | 4,174 degree markers and 2,596 function tokens occur as first unknowns. | Medium. Reuse the existing exact degree/radian conversion. Measure how often the argument is a declared angle or an explicit rational multiple of π. Inverse functions require a specified branch. |
| Structured answers and explicit variable declarations | 23,607 reference-side structure or domain ambiguities, plus the symbol families above. | Medium to high. Distinguish sets, tuples, assignments, predicates and multipart keys. Tie each expected variable and component to the question. |
| Indexed roots, algebraic endpoints and nonlinear relations | 546 indexed-root diagnostics. The baseline also separately identifies 205 reference-side irrational relation operands and 171 non-affine differences. | Higher. Preserve undefined points and certify signs and endpoint ordering. Bound intermediate coefficients, refinement steps and witness construction. [Quadratic relations with rational boundaries](quadratic-relations.md) |
| Completion extraction | 76,343 actual-side diagnostics grouped as extraction or conflict. | High risk of false credit from selecting one of several answers. An operand, contradictory declaration or unfinished reasoning block must stay reviewable. |

The OpenR1 totals also separate malformed syntax and resource limits. The existing constraints for polynomial degree, coefficient bits, token count, work and input length remain part of the release contract. [Execution limits](../docs/architecture.md) · [Full native diagnostics](openr1-v011-replay.json)

For 1,847 generations the key first stopped at the TeX sine, cosine or tangent command. Only 255 of those keys contain π or a degree mark anywhere in the expression. Even those can contain variables or a non-special angle. The other 1,592 lack either marker. Exact special-angle evaluation alone has a narrower opportunity than the raw function-token count suggests. [Development counts](openr1-v011-development-gaps.json) · [External algebra and extraction checks](external-algebra.md)

## Architecture and algorithm choices

The Rust parser evaluates directly into typed rational polynomials, exact constants or real solution-set boundaries. Prepared references and batch caches retain these values. Python, JavaScript, WebAssembly and both CLIs use the same Rust implementation. Reusing the existing multiplication and radical operations was sufficient for the first change. Preserve this direct path for rational workloads. Explicit declarations, multiple variables and domains with excluded points warrant separate value types. For example, cancellation in a rational function must retain the original denominator's zeros before comparing domains. [Public APIs](../docs/api.md) · [Mathematical semantics](../docs/semantics.md)

For real algebraic endpoints, a square-free polynomial with a certified isolating interval can identify a particular root. A sign decision may require refinement. The verifier must charge this work, separate repeated roots and exercise equality at the endpoints. Sage exposes an exact algebraic-real domain. SymPy's isolating intervals and exact roots provide a second implementation for tests. Akritas describes continued-fraction isolation for integral univariate polynomials. [Sage algebraic numbers](https://doc.sagemath.org/html/en/reference/number_fields/sage/rings/qqbar.html) · [SymPy root isolation](https://docs.sympy.org/latest/guides/solving/find-roots-polynomial.html) · [Akritas, 1978](https://faculty.e-ce.uth.gr/akritas/articles/3.pdf)

Two Rust implementations merit evaluation before building a general solver. AlkAhest CAS 3.15.1 exposes a budget-aware real-root isolation entry point and declares Apache-2.0. Algebraeon Rings 0.0.17 contains isolated algebraic numbers and declares GPL-3.0-only. For a future integration, compare exact roots, cancellation behavior, coefficient growth, WASM support and binary size on the same inputs. This milestone adds zero runtime dependencies. [AlkAhest root API](https://docs.rs/alkahest-cas/3.15.1/alkahest_cas/poly/real_roots/index.html) · [AlkAhest package metadata](https://crates.io/api/v1/crates/alkahest-cas/3.15.1) · [Algebraeon modules](https://docs.rs/algebraeon-rings/0.0.17/algebraeon_rings/) · [Algebraeon package metadata](https://crates.io/api/v1/crates/algebraeon-rings/0.0.17)

The existing [angle-unit benchmark](angle-units.md) covers unit conversions. Calling a trigonometric function on an angle is a separate operation. The wider v0.2 program includes systems, multivariate and rational algebra, complex domains, matrices and vectors, discrete operations, compound dimensions and rounding, and calculus. Each needs a declared answer meaning, an independent exact oracle and a bounded evaluator. These first-token measurements give no comprehensive demand estimate for differentiation, eigenvectors or differential equations. Benchmark those on suitable independent data.

## Development and test cadence

The development data makes explicit variable declarations and structured answers priorities. A declared variable list lets multivariate polynomial tests compare exact coefficient maps. Rational functions additionally need to retain excluded inputs through cancellation. Shared real-domain and unit declarations can then support scientific quantities, inequalities and selected function identities. Modular arithmetic and exact matrix operations can advance independently when a dataset or integration supplies an explicit rubric. Calculus verification needs a declared variable and domain, with constants of integration or singular points accounted for as applicable.

During implementation, run the affected tests against equal and unequal answers, an out-of-scope or undefined input, and a resource or extraction edge case. Run a small development sample if a change targets a recurring notation. Use the full cross-language suite and full OpenR1 comparison at milestone boundaries and before release. Reserve held-out data for evaluating frozen changes. [Exact-angle milestone](trig.md) · [Full radical milestone](radical-milestone.md) · [Full algebra milestone and question-level audit](algebra-milestone.md)

## Reproduce

Use the immutable v0.1.1 PyPI wheel, Python 3.11+ and PyArrow 26.0.1. Download the 20 source files from the pinned revision as described in the baseline. Every input digest and the complete development histogram must match before the script writes a result. [Data and installation](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m pip install verimath==0.1.1 pyarrow==26.0.1
python benchmarks/openr1_gaps.py data/openr1/all --output development-gaps.json
~~~
