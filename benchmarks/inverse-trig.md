# Exact principal inverse angles

VeriMath’s v0.2 development branch compares real angles written with `arcsin`, `arccos` and `arctan`. A reference of `arcsin(1/sqrt(10))` accepts `arctan(1/3)`. Adding a full revolution changes the answer. The stable v0.1.1 package predates this feature. [Labelled examples](../examples/inverse-trig.jsonl) · [Recorded CLI session](../examples/inverse-trig.cast)

| Reference | Submission | Decision |
|---|---|---|
| `arccos(-1/3)` | `pi-arccos(1/3)` | Equivalent |
| `arcsin(sin(5pi/6))` | `5pi/6` | Different, the principal result is π/6 |
| `arctan(1/3)` | `arctan(1/3)+2pi` | Different, the angles are one revolution apart |
| `1/3` | `sin(pi-arcsin(1/3))` | Equivalent |
| `0` | `arccos(-1-1/10^30)` | Review, outside the real domain |
| `pi/10` | `arcsin((sqrt(5)-1)/4)` | Review, this equality needs an additional identity |

## Semantics

Results are in radians. Arcsine returns an angle in [−π/2, π/2], arccosine in [0, π], and arctangent in (−π/2, π/2). Arcsine and arccosine require real inputs in [−1, 1]. Parentheses or braces enclose compound arguments. A TeX fraction can supply an entire ungrouped argument. The short names `asin`, `acos` and `atan` also work. Degree-marked inputs, variable-dependent inverses, ambiguous inverse notation such as `sin⁻¹`, and complex branches go to review. [NIST principal-value definitions](https://dlmf.nist.gov/4.23.ii)

For angles on the 15° grid, the engine produces an exact multiple of π. For another supported angle, it retains the entire quadrant number and the square of the sine of the displacement from that quadrant’s lower boundary. Inside a quadrant this displacement lies strictly between 0 and π/2, where the squared sine is strictly increasing. Equality of both components proves equality of the angles. Keeping the entire quadrant number preserves full revolutions.

A shift by an integer multiple of π/2 changes the quadrant. Reflection also replaces the squared sine of the displacement with its complement. Applying a direct function uses the quadrant to recover the sign and the exact constant engine to evaluate the magnitude. Some additional sums, products, roots or off-grid comparisons exceed that representation. The grader then abstains. Sign checks use outward bounds when a sum contains terms of mixed signs. An unresolved sign at the configured precision limit returns a resource diagnostic.

## Development sample

The v0.1.1 gap audit found `\arccos` as the first unknown token in 335 development generations on the reference side and `\arcsin` in 223. To test what changes on real responses, we selected every reference containing the text `arcsin`, `arccos` or `arctan` among the first 4,096 keys in pinned development shard zero. Four questions qualified, with ten generations. The preceding development build abstained on all ten. The new build accepted four and abstained on six. This filtered sample gives no corpus-wide coverage estimate. [Gap audit](development-gaps.md) · [Row-level results and hashes](inverse-trig-results.json)

| Shard row | Result | Independent evidence |
|---|---|---|
| 1395 | Both generations accepted | Set A=(0,0), B=(3,0), D=(0,4), C=(3,1). The circle with diameter AB intersects BD again at M=(48/25,36/25). Slopes AM=3/4 and AC=1/3 give tan(∠CAM)=1/3, exactly as submitted. |
| 2520 | Both generations abstained | The question asks for an angle and a distance. Its reference has an empty fraction numerator. |
| 3769 | One accepted, three abstained | Place a regular tetrahedron at (1,1,1), (1,−1,−1), (−1,1,−1), (−1,−1,1). Scaled directions of the two segments are (−1,−1,−4) and (4,1,−1). Their absolute dot product is 1 and both squared lengths are 18. The acute line angle is arccos(1/18). |
| 3942 | One accepted, one abstained | The accepted angle equals the reference. The text refers to Figure 1, which is missing from the prompt. The orientation of two squares affects the angle. This is key agreement only. |

## Focused benchmark

The 24 exact TeX pairs use four Pythagorean triples, with 12 equivalent angles and 12 unequal angles distinguished by sign, supplement or revolution count. Each process completed one warm-up and three timed sweeps on Windows x86-64. VeriMath used one worker and disabled its reference cache. Math-Verify used LaTeX extraction with string fallback disabled. SymPy’s Lark adapter simplified the difference and abstained when it could not establish whether it was zero. The timings include parsing and verification. No engine produced a false acceptance or false rejection on these 24 pairs. [Driver](inverse_trig.py) · [Timing, memory and package versions](inverse-trig-results.json)

| Engine | Correct | Abstained | Median / p95 µs | Pairs/s | Peak MiB |
|---|---:|---:|---:|---:|---:|
| Previous development build | 0 | 24 | 0.4 / 1.1 | 1,403,509 | 27.47 |
| Development with inverse angles | 24 | 0 | 12.4 / 16.0 | 76,287 | 27.91 |
| Math-Verify 0.9.0 | 24 | 0 | 9,865 / 17,414 | 95.0 | 70.83 |
| SymPy 1.14.0 with Lark | 12 | 12 | 87,690 / 107,971 | 11.1 | 69.23 |

## Reproduce

For a quick check, run the labelled cases with the checkout’s wheel installed. For the comparison, build this checkout in release mode and install a release-mode wheel from the preceding commit `2f84289` in a separate environment with psutil 7.2.2. Both development wheels carry the repository’s existing version number. Their native binary hashes identify the builds. Use CPython 3.12, Math-Verify 0.9.0, SymPy 1.14.0, Lark 1.2.2, latex2sympy2-extended 1.11.0 and psutil 7.2.2 for the comparison. Supply the optional pinned shard with PyArrow 26.0.1 for the ten-response replay. [Dataset revision and download](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m verimath check-labels examples/inverse-trig.jsonl
python benchmarks/inverse_trig.py --previous-python /path/to/previous/python --shard train-00000-of-00020.parquet --output inverse-trig-results.json
~~~
