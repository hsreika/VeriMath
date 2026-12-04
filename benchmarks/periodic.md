# Comparing periodic solution sets

Use the v0.2 development rubric `periodic` when a question asks for every member of a discrete periodic family. The answer key `2k, k∈ℤ` accepts `{4n | n∈ℤ} ∪ {4n+2 | n∈ℤ}`. Submitting just `4n, n∈ℤ` misses the integers congruent to 2 modulo 4. [Labelled examples](../examples/periodic.jsonl) · [Recorded CLI session](../examples/periodic.cast)

~~~python
from verimath import Verifier

grade = Verifier(answer_type="periodic")
assert grade.verify("π/4 + πk, k∈ℤ", "5π/4 - πn, n∈ℤ").equivalent is True
assert grade.verify("π/4 + πk, k∈ℤ", "π/4 + 2πn, n∈ℤ").equivalent is False
assert grade.verify("π/4 + πk, k∈ℤ", "π/4 + πn").equivalent is None
~~~

The same rubric is available through Rust’s `Verifier::with_rubric`, JavaScript’s `createVerifier({answerType: "periodic"})`, either CLI’s `--answer-type periodic` option and the development playground’s **Compare periodic solutions** example.

## Supported answers

Each family has the form a + bk over all integers k, with nonzero b. Both coefficients must be rational, or both rational multiples of π. A union must use a common scale across its families. The index may be renamed. Use a comma and a declaration, or set-builder braces with a vertical bar. The solved variable can appear on the left as in `x=2kπ, k∈ℤ`. It defaults to x and can be set via `variable`. The solved variable and its bound index must be distinct in such an assignment.

The parser reads `k in Z`, `k∈ℤ`, TeX `k\in\mathbb{Z}` and the compact `k\inZ` found in dataset exports. Both `∪` and `\cup` form unions. An empty set can be written `∅` or `{}`. A terminal boxed family may carry its index declaration in the adjoining phrase “where k is an integer” or its supported TeX equivalent. A missing declaration, extra index restriction, nonlinear family or incomplete multipart reference goes to review when the parser cannot establish the full set. Selecting this rubric for a multipart question can still misgrade an incomplete key that happens to be a valid periodic family. Question-level review matters.

## How equality is decided

Taking the absolute value of the period and reducing the offset into [0, period) gives a unique representation for a single family. One family contains another exactly when both the period ratio and the offset difference divided by the containing period are integers. This often settles a union directly.

For the remaining comparisons, the least common positive period of rational steps is the least common multiple of their reduced numerators divided by the greatest common divisor of their denominators. The engine compares every covered residue in one complete common period. Exceeding 32 input families or 4,096 generated residues per operand returns a resource diagnostic. The existing arithmetic, time, cancellation and input limits also apply. A separate test checks 48 deterministic union comparisons by evaluating integer membership throughout a complete period. [Membership tests](../tests/test_periodic.py) · [SymPy’s related ImageSet representation](https://docs.sympy.org/latest/modules/sets.html#sympy.sets.fancysets.ImageSet)

## Development replay

We screened the first 8,192 reference keys in pinned OpenR1 development shard zero for integer-membership notation. Fourteen keys qualified, with 29 original responses. The previous build’s default rubric abstained on all 29. Supplying the new periodic rubric as a research comparison gave five matches and 24 abstentions. All five matches agreed with independently derived solutions to the source equations. The sample contains other question types and malformed keys. It does not estimate full-dataset coverage. [Question and generation locators, build hashes and decisions](periodic-results.json)

| Shard row | Derivation and observed decisions |
|---|---|
| 1618 | Write s = sin x and c = cos x. The tangent and cotangent require both to be nonzero. The equation reduces to s+c = 2√(sc). Its right side is nonnegative, so both must be positive and equal. The solutions are π/4 + 2πk. One response supplied the integer declaration with the box and passed. The other omitted it from the final answer and went to review. |
| 2262 | The equation factors as (s+c)(s−c)(s−c+3/2) = 0. Since abs(s−c) ≤ √2 < 3/2, only s = ±c are possible. All these points satisfy the original denominator restrictions. Both responses gave π/4 + πk/2 and passed. |
| 7538 | On the original domain, tan(5π/2+x) = −cot x and (cos(2x)−1)/cos²x = −2tan²x. Thus tan³x = −1, giving −π/4 + πk. Both submissions stated the same set as 3π/4 + πn and passed. |

The replay compares the accepted boxed formulas to the derived offsets and periods using SymPy’s Lark parser and rational arithmetic. The other 11 shortlisted questions include a periodic interval union and a question asking for both a parameter range and a family of solutions. No submission on those questions received a decision.

## Focused benchmark

The 24 TeX pairs contain 12 equivalent and 12 unequal solution sets. Labels come from independently enumerating integer membership across one complete period. Both engines received the same source strings in separate Windows x86-64 processes. VeriMath used the periodic rubric, one worker and no reference cache. Math-Verify 0.9.0 used its LaTeX extractor with string fallback disabled. Every Math-Verify pair abstained through that interface. Five measured sweeps followed a warm-up. [Driver](periodic.py) · [Machine-readable measurements](periodic-results.json)

| Engine | Correct | False accepts | False rejects | Abstained | Median / p95 µs | Pairs/s | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| VeriMath development | 24 | 0 | 0 | 0 | 7.6 / 13.8 | 110,752 | 27.97 |
| Math-Verify 0.9.0 | 0 | 0 | 0 | 24 | 280.7 / 386.1 | 3,362 | 65.66 |

## Reproduce

The labelled cases run offline with the development wheel installed. For the comparison, use CPython 3.12, psutil 7.2.2, Math-Verify 0.9.0, latex2sympy2-extended 1.11.0, SymPy 1.14.0 and Lark 1.2.2. The optional development replay also requires PyArrow 26.0.1 and a separate environment with a release-mode wheel built from commit `7c4d472`. Both development builds retain the repository’s existing version number. The report identifies their native binaries by SHA-256. [Pinned dataset download](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m verimath check-labels examples/periodic.jsonl
python benchmarks/periodic.py --previous-python /path/to/previous/python --shard train-00000-of-00020.parquet --output periodic-results.json
~~~
