# TeX-sized parentheses in model answers

VeriMath RC39 can grade `\left(\frac{13}{2}\right)^2` against `169/4`. On 33,770 original OpenR1 completions, matched TeX-sized parentheses accounted for nine new exact decisions. Seven submissions matched their keys. The two that differed both illustrate a problem with training against the supplied key. [Terminal recording](../examples/sized-parentheses.cast) · [Grouping rules](../docs/semantics.md#factored-polynomials)

| Full replay, first generation | Rows | Newly graded | Changed diagnostic, still ungraded | Byte-identical records |
| --- | ---: | ---: | ---: | ---: |
| Shard 0 | 11,257 | 4 | 1 | 11,252 |
| Shard 1 | 11,257 | 4 | 3 | 11,250 |
| Shard 19 | 11,256 | 1 | 5 | 11,250 |

Every previously decided answer kept its verdict. The replay checked all nine new decisions using strict SymPy LaTeX parsing and exact simplification after independently reading each terminal box. It treated the decimal key as a rational number. With the full model replies, all nine controls using the submitted expression as the key matched and all nine controls adding one to that key differed. These comparisons establish equality of the final expressions. Proof quality and whether an answer is fully factorized require their own rubrics. [Inputs, row IDs and results](sized-parentheses-results.json)

## Two differences worth reviewing

- **Rounded probability.** The key is `0.370`. For 100 balls placed independently and uniformly in 100 boxes, exactly one ball lands in the last box with probability `100 × (1/100) × (99/100)^99`. The model gave that exact value, approximately `0.36972963765`. A grader configured with an absolute tolerance of `0.0005` accepts it. The source question specifies no rounding precision.
- **Population units.** The question gives an initial population of 6 billion and requests the result in billions after ten years. The model supplied `6(1+x/100)^10`. The reference starts at 60. At zero growth the model returns the stated starting population and the key returns ten times that value.

## Does a TeXForm frontend help?

We used the installed TeXForm 0.12.0 `equiv` profile on both operands before calling the same verifier. We tested its documented default normalization and a compact serialization of its transformed document. Both retained the `\left` and `\right` commands. Compact serialization preserved the decimal token. The default spaced output rendered `0.370` as `0 . 370`, which VeriMath declined to parse. For this syntax the native parser can check the matching delimiters, charge its existing work budget and retain original byte offsets without a second parser. A tree adapter for other TeX structures is a separate engineering question. [TeXForm comparison guide](https://texform.dev/docs/compare-formulas)

| Warm verification of the nine extracted pairs | Pairs graded | Median µs/pair | p95 µs/pair |
| --- | ---: | ---: | ---: |
| RC38 native | 0 | 11.20 | 11.47 |
| TeXForm default + RC38 | 0 | 22.58 | 25.95 |
| TeXForm compact + RC38 | 0 | 24.79 | 24.97 |
| RC39 native | 9 | 46.51 | 48.61 |
| TeXForm default + RC39 | 8 | 49.80 | 50.86 |
| TeXForm compact + RC39 | 9 | 61.00 | 62.67 |

The timing sample deliberately selects the nine previously ungraded pairs. RC38 returned early on each. Timings include Python dispatch, optional normalization of both operands and uncached verification. Each configuration warmed up for 100 sweeps, then ran eleven timed groups of 100 sweeps, rotating method order. The table summarizes the mean time per pair in each group. The p95 is the slowest group. File loading, parser startup and completion extraction are outside this timing. [Raw samples](sized-parentheses-results.json)

## Reproduce

Export generation zero from pinned OpenR1 shards 0, 1 and 19. The driver checks the SHA-256 of each input and compares ordered CLI output using four workers. The dataset card specifies Apache-2.0. [Exports and pinned downloads](parallel-jsonl.md#reproduce) · [OpenR1 data card](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k)

Build RC38 and RC39 in release mode in separate Python environments and install `texform==0.12.0` in both. In the RC39 environment install `pyarrow`, `sympy==1.14.0` and `antlr4-python3-runtime==4.11.1`. The measurements used CPython 3.12.16 and Rust 1.100.1 on Windows 11 x64 with an AMD Ryzen 7 7840HS. [Benchmark driver](sized_parentheses.py) · [RC38 source](https://github.com/hsreika/VeriMath/commit/2a1c54d)

~~~sh
python benchmarks/sized_parentheses.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC38_PYTHON --output local-results.json
~~~
