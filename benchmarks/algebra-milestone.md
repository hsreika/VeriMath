# Algebra milestone on OpenR1

The v0.2 development engine decided **223,539 of 456,559 responses (48.96%)**. The previous radical milestone decided 223,112 (48.87%) and the published v0.1.1 engine decided 222,534 (48.74%). Each of the 223,112 previously decided responses kept its verdict. Of the 427 new decisions, 402 matched the stored key and 25 differed. A separate exact calculation agreed with all 427 comparisons. [Full replay](algebra-milestone-replay.json) · [Every transition by partition](algebra-milestone-transitions.json) · [Independent review](algebra-milestone-review.json)

| Partition | Responses | Published v0.1.1 decisions | Previous milestone decisions | Current decisions | New matches / differences |
| --- | ---: | ---: | ---: | ---: | ---: |
| Development | 440,433 | 215,427 | 215,988 | 216,397 | 389 / 20 |
| Held out | 16,126 | 7,107 | 7,124 | 7,142 | 13 / 5 |

This replay used all 225,129 question rows in the 20 pinned shards. It compares a response with the supplied reference, using completion extraction and the existing question-derived choice settings. The default replay exercises quadratic predicates and irrational interval boundaries. Rational-function questions require an explicit domain rubric, which has its own evaluation. There were 233,020 abstentions, including 1,150 resource-limit outcomes. Another 371 responses moved from unsupported to a more specific review outcome. [Partition and policy](stable.md#openr1-all-questions-and-generations) · [Rational-function evaluation](rational-functions.md)

## When the answer key omits a solution

The strongest distinction appears on shard 11, row 5755. Set u = √(x²+1). The original inequality becomes (u−3)(u+1) ≥ 0. Since u ≥ 1, the solution is x² ≥ 8. Both submissions gave the two branches. The stored key gave only x ≥ √8. At x = −4 the submitted answer and original inequality hold, while the key does not. [Recorded CLI comparison](../examples/algebra-milestone.cast)

We went back to the original prompts for **all 20 newly rejected development responses**. Fifteen final boxes differed from the requested mathematical result. Four solved the problem despite disagreeing with the key. One prompt referred to a graph missing from its text, so its rejection could only be checked against the key. These are the complete newly rejected development cases. Estimating overall false acceptance or false rejection would require a representative independent audit that also includes matches and abstentions. [Prompt audit program](algebra_prompt_audit.py) · [Per-question results and source hashes](algebra-milestone-prompts.json)

| Shard / row | Responses | Independent derivation or limitation |
| --- | ---: | --- |
| 1 / 7178 | 2 | For the range subquestion, additivity and positivity imply monotonicity and f(x)=2x. The ellipse is 3x²+4y²≤12. The line meets it when 4+3a²≥9. On the ellipse the range of x−y²/2 is [−13/6,2], by minimizing x−3/2+3x²/8 and maximizing x. Both boxes omit the upper bound. |
| 1 / 7759 | 2 | Read 9.220 as the exercise number. The real domain is x≤−2 or x≥−1. Squaring against the positive right side gives 2x<√(x²−x+1). Negative x in the domain all qualify. For x≥0, solve 3x²+x−1<0. The decimal boxes truncate the unbounded negative branch. |
| 5 / 595 | 2 | Put u=x/3 and v=y. The line cuts the unit circle at two points when m²<18. Their physical position vectors have dot product 5((m/3)²−1). A nonobtuse angle requires m²≥9. Both boxes include the tangencies. |
| 8 / 1988 | 1 | The chord midpoint has distance d=k/√2 from the origin. The vector sum has length 2d and the chord has length 2√(4−d²). This gives 1≤d<2. The box excludes valid k between √2 and 2. |
| 11 / 5755 | 2 | Both boxes include the negative and positive branches derived above. The key omits the negative branch. |
| 12 / 4719 | 1 | Set u=(x+1)²−4>0. The decreasing log base 1/12 crosses u−13 at u=12. Thus 4<(x+1)²<16. The submitted inner endpoints differ. |
| 12 / 6023 | 1 | The question requires the sign pattern of a plotted function. Figure 1-4 is absent from the supplied text. The original question remains unadjudicated. |
| 12 / 9005 | 1 | On the unit circle the distance expression reduces to 2−x−y and ranges over [2−√2,2+√2]. Its complement gives the disjoint case. The box uses 2 as the upper branch's boundary. |
| 12 / 10454 | 2 | The open interval (−1,2) lies inside the negative set of q(x)=x²−ax−a² exactly when q(−1)≤0 and q(2)≤0. Strict convexity gives strict negativity inside. Both boxes correctly include the limiting parameter values −1−√5 and (1+√5)/2. The key omits them. |
| 13 / 1684 and 13 / 10868 | 2 | Write the log base as A/B and its argument as AB/d². Require AB>0 and A≠B. Comparing with 1 gives (A−B)B(B²−d²)≥0. The driver solves these polynomial conditions with the coefficients from each question. One box loses a real interval and the other includes points outside the domain. |
| 15 / 1700 | 1 | A constant average monthly growth rate over two months gives 560(1+x)²=830. The box treats the growth as an additive difference. |
| 17 / 214 | 2 | On 0<x<2, x≠1, the combined logarithm has argument (x+1)(2−x). Below 1 it must exceed 1. Above 1 it must be less than 1, giving x>(1+√5)/2. Both boxes replace that boundary by 1.99996. |
| 17 / 10827 | 1 | Set tᵢ=abs(xᵢ)>0. Multiplying the cyclic equations gives abs(p)ⁿ=∏(tᵢ³+2/tᵢ³)≥(2√2)ⁿ. Equality forces every tᵢ³=√2 and each sign is fixed by p, yielding only one solution. Above the bound two constant cycles exist. The question asks for at least two solutions, so the endpoints in the box must be excluded. |

## Independent calculation and timings

The review reads the final box using a separate extractor. It parses bounded arithmetic with Lark and converts decimals to exact rationals. SymPy computes real solution sets for equations, inequalities, chains and interval unions. The reviewer checks whether the symmetric difference of the sets is empty. Development data was used to design the reviewer. The same implementation then evaluated held-out changes with only aggregate results reported. [Review grammar](algebra_milestone_review.py) · [SymPy real equation solver](https://docs.sympy.org/latest/modules/solvers/solveset.html) · [SymPy inequality solver](https://docs.sympy.org/latest/modules/solvers/inequalities.html)

A separate controlled benchmark combines 68 rational-boundary and 48 irrational-boundary comparisons. There are 58 equal and 58 unequal solution sets. Each engine ran in a fresh process on the same fixed shuffle, with one warm-up and three timed sweeps. VeriMath ran with one worker and the reference cache disabled. Times include parsing both inputs. Peak memory includes the Python process. [Driver](algebra_milestone_controls.py) · [Versions, hashes and timings](algebra-milestone-controls.json)

| Engine | Correct / 116 | False acceptances | False rejections | Abstentions | Median / p95 | Pairs/s | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous VeriMath milestone | 0 | 0 | 0 | 116 | 3.8 / 5.0 µs | 243,902 | 29.69 |
| Current VeriMath milestone | 116 | 0 | 0 | 0 | 13.3 / 21.5 µs | 72,360 | 27.84 |
| Math-Verify 0.9.0 | 92 | 0 | 24 | 0 | 13,570 / 30,262 µs | 62 | 74.97 |

These timings describe short labelled predicates and intervals on the recorded Windows host. The earlier engine's timings measure abstention on this workload.

## Checks outside OpenR1

MATH-500 stayed at 36 matches to 500 worked solutions. All 366 rational positive controls and 366 negative controls passed. On OlympiadBench, 501 of 573 eligible keys compared equal to themselves, up from 500 at the previous milestone. Only one worked solution matched its key. On the Khan Academy one-step equation exercise, all 324 correct solutions matched, all 324 altered solutions differed, and all 324 reported counterexamples passed independent substitution. [MATH-500 results](algebra-milestone-math500.json) · [OlympiadBench and Khan Academy results](algebra-milestone-external.json)

The core Python run passed 317 tests. A separate clean installation with Polars, Hugging Face Datasets and Inspect AI passed all 18 tests in the three optional integration modules. The platform run caught a fixture that still expected a quadratic inequality to abstain. Its replacement checks the exact interval, an open-endpoint mismatch and a cubic outside the supported fragment. All 19 verification jobs and five JavaScript jobs passed at `e3ac774`. [Verification CI](https://github.com/hsreika/VeriMath/actions/runs/47287428987) · [JavaScript CI](https://github.com/hsreika/VeriMath/actions/runs/47287433134)

## Reproduce

Build the candidate at `efc04a09b03d0c1d1fd7039cd5fc7a2ac9834ea4` and the previous engine at `5dd415e` in separate Python environments with `maturin develop --release --locked`. Use the same Python version for both. Both manifests identify the installed package as 0.1.1. The comparisons record the native module hashes. The candidate environment used Python 3.12.16, PyArrow 26.0.1, SymPy 1.14.0, Lark 1.2.2, psutil 7.2.2, Math-Verify 0.9.0 and latex2sympy2-extended 1.11.0. The previous environment needs PyArrow and psutil. The external comparisons use a separate environment containing published VeriMath 0.1.1 and PyArrow. Use the benchmark drivers in this report's checkout. [Pinned OpenR1 inputs](stable.md#openr1-all-questions-and-generations) · [MATH-500 and other input locations](radical-milestone.md#reproduce-the-milestone)

~~~sh
python benchmarks/openr1_full.py data/openr1/all --output replay.json
python benchmarks/openr1_compare.py data/openr1/all --baseline-python /path/to/previous/python --baseline-report benchmarks/radical-milestone-replay.json --review data/development-changes.jsonl --output transitions.json
python benchmarks/algebra_milestone_review.py data/development-changes.jsonl --transitions transitions.json --directory data/openr1/all --baseline-python /path/to/previous/python --output review.json
python benchmarks/algebra_prompt_audit.py data/openr1/all data/development-changes.jsonl --output prompts.json
python benchmarks/algebra_milestone_controls.py --previous-python /path/to/previous/python --output controls.json
python benchmarks/math500.py data/test.jsonl --baseline-python /path/to/published/python --output math500.json
python benchmarks/external_algebra.py data/OE_TO_maths_en_COMP.parquet data/linear_equations_1.html --baseline-python /path/to/published/python --output external.json
~~~
