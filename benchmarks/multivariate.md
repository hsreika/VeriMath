# Multivariable polynomial verification

On the v0.2 development branch, declare the independent real variables when a question asks whether two polynomial formulas are equal for all inputs. The verifier expands the expressions and compares each monomial's exact rational coefficient. For example, `(x+y)^2` and `x^2+y^2` differ in the coefficient of `x*y`. Checking only the origin would miss that difference. [Recorded CLI session](../examples/multivariate.cast)

~~~python
from verimath import Verifier

grade = Verifier(variables="x,y")
assert grade.verify("(x+y)^2", "x^2+2*x*y+y^2").equivalent is True
assert grade.verify("(x+y)^2", "x^2+y^2").equivalent is False
assert grade.verify("y", "(x*y)/x").equivalent is None
~~~

Use `Verifier::with_variables(config, "x,y")` in Rust, `createVerifier({ variables: "x,y" })` in JavaScript or `--variables x,y` with either CLI. A JSON Lines record accepts `"variables":"x,y"`. In the development browser checker select **Multivariable polynomial**. Give the variable names in the question metadata. Both operands use the same names, and reordering the declaration preserves its meaning. [Reviewed examples](../examples/multivariate.jsonl)

## Scope and limits

- Declare one to eight distinct lowercase ASCII names or supported Greek letters. Names have a 32-byte limit and the declaration has a 256-byte limit. Mathematical names such as `pi`, `sin` and `e` are reserved. A declared Greek letter can appear in Unicode or its supported TeX spelling. [Greek spellings](greek-variables.md)
- Write products as `x*y`, `2x`, `x y` or adjacent parenthesized factors. A run of ASCII letters denotes a single name. With variables `x,y`, the spelling `xy` needs review. With `x,y,xy`, it denotes a third variable. Use `width*(height+1)` to disambiguate multiplication from function application.
- Division by a nonzero rational constant is supported. A denominator that retains a variable goes to review, including `(x*y)/x`, because cancellation could discard the undefined points. Use an explicit product or parentheses after a slash.
- The default total degree limit is 32 and the maximum configurable degree is 128. Each intermediate coefficient map holds at most 1,024 nonzero monomials. Work, coefficient bits, time, syntax depth, input size and token limits also apply. A limit returns an undecided diagnostic. [Implementation](../src/multivariate.rs)
- Use this rule for identities over independent real inputs. Equations relating the variables, restricted input sets, and requirements to present an answer in a particular factored form need their own grading rules.

## Focused benchmark

The corpus contains 16 identities and 16 near misses. Every near miss changes a coefficient while still agreeing wherever `x=y`. SymPy 1.14.0 determines the labels by testing the difference in the rational polynomial ring. VeriMath and Math-Verify both received the rendered TeX expressions and agreed with all 32 labels, with zero false acceptances, false rejections or abstentions on this corpus. [Benchmark code](multivariate.py) · [SymPy polynomial domains](https://docs.sympy.org/latest/modules/polys/domainsintro.html)

| Engine | Median | p95 | Pairs/s | Peak process memory |
| --- | ---: | ---: | ---: | ---: |
| VeriMath development build | 14.75 µs | 26.70 µs | 58,576 | 27.58 MiB |
| Math-Verify 0.9.0 | 27.01 ms | 50.43 ms | 34.5 | 73.36 MiB |

One Windows x86-64 machine ran each engine in a separate Python 3.12 process, with one warm-up and five timed sweeps of the same 32 pairs. The times include parsing and comparison in each engine's configured adapter. VeriMath used one worker and disabled the reference cache. Math-Verify used TeX extraction with string fallback disabled and its normal internal caches. These timings describe repeated calls on this workload. The report includes the corpus and native binary digests. [Machine-readable results](multivariate-results.json)

## Reviewed development questions

From the first 4,096 questions of development shard 0, five formula questions were selected after reading their prompts. All ten supplied generations were graded as complete responses against the supplied keys. With no declarations the verifier abstained on all ten. With prompt-derived variable declarations it accepted seven and abstained on three. This measures agreement with these keys under the indicated rubric. The selection supplies no population-wide accuracy or coverage estimate.

| Zero-based row | Question | Variables | Accepted / reviewed |
| ---: | --- | --- | --- |
| 655 | Area of a triangle | a, b | 0 / 2. Both submissions use the joined spelling `ab`. |
| 892 | Cost of tomatoes and cabbage | a, b | 1 / 1. One submission adds currency text after the box. |
| 1424 | Regions formed by lines | n, p | 2 / 0 |
| 1741 | Term in a binomial expansion | x, y | 2 / 0 |
| 2054 | Triangles in a triangulation | m, n | 2 / 0 |

## Reproduce

Build the development checkout in release mode for the Python interpreter running the benchmark. The quick check runs the 20 hand-labelled examples. Add the optional pinned development shard to reproduce the ten-response replay. [Pinned dataset and download procedure](stable.md#openr1-all-questions-and-generations)

~~~sh
maturin develop --release --locked
python -m verimath check-labels examples/multivariate.jsonl
python -m pip install sympy==1.14.0 math-verify==0.9.0 latex2sympy2-extended==1.11.0 psutil==7.2.2 pyarrow==26.0.1
python benchmarks/multivariate.py --shard data/openr1/all/train-00000-of-00020.parquet --output multivariate-results.json
~~~
