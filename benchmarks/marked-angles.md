# Comparing marked angles

The v0.2 development engine accepts `90°` and `π/2 rad` as the same angle measure. It distinguishes `30°` from `390°`. A bare `90` compared with `90°` goes to review. If the question says an unlabelled number is in degrees, supply `unit="deg"` to use that scale. [Labelled examples](../examples/marked-angles.jsonl) · [Recorded CLI comparisons](../examples/marked-angles.cast)

~~~python
from verimath import Verifier, verify

assert verify("90°", r"\frac{\pi}{2} rad").equivalent is True
assert verify("30°", "390°").equivalent is False
assert verify("90°", "90").equivalent is None
assert Verifier(unit="deg").verify("90°", "90").equivalent is True
~~~

Both operands must identify their unit in automatic mode. It recognizes the degree symbol, TeX degree marks, `deg`, `rad`, and the full degree and radian names. A label may appear inside the final box or immediately after it. Conversion uses the exact identity 1° = π/180 rad. For a compound magnitude, put the whole calculation in parentheses, as in `(2^3)°`. The degree mark in `sin 30°` still belongs to the sine argument. A box introduced as the complement, supplement or half of an angle goes to review. Temperature scales need a different interpretation. [Mathematical contract](../docs/semantics.md#explicit-angle-measures-on-the-v02-development-branch) · [BIPM SI Brochure, Table 8](https://www.bipm.org/en/si-brochure-9)

## Measured scope

The stable gap audit counted 4,174 development generations in which a superscript degree mark was the first unknown token. For a focused check, we screened the first 2,048 keys of the pinned first development shard for a degree mark. Nine questions qualified, with 20 original responses. The prior development engine abstained on all 20. The new engine matched nine and left eleven ungraded. Each new match had the same explicit degree value as the key under a separate final-answer reader. This selected sample measures the change on those responses. A corpus-wide estimate needs a milestone replay. [Gap audit](development-gaps.md) · [Inputs, hashes and verdicts](marked-angles-results.json)

| Shard-zero row | New matches | Check against the original question |
|---|---:|---|
| 170 | 2 | Scale AP=PQ=QB=BC to 1. If A is the apex angle and AB=AC=L, triangle APQ gives L=1+2 cos A. Since BC=2L sin(A/2), the triple-angle identity gives 2 sin(3A/2)=1. Q lies inside AB, so L>1 and A<90°. Thus A=20°. Angles ACB and ABC are 80°. Triangle QBC has equal sides QB and BC, so QCB=50° and PCQ=30°. |
| 472 | 2 | TX bisects ATB and X is equidistant from A and B. If TA≠TB, the angle bisector and the perpendicular bisector of AB meet at the midpoint of arc AB on the circumcircle of ATB. That forces X onto both circumcircles ATB and ABC. Since A, B and X determine the circle, this would put the interior point T of chord AC on that circle. Hence TA=TB. The same argument at Y gives TB=TC. T is therefore the midpoint of diameter AC and angle B is 90°. Conversely the right triangle with T at its circumcenter satisfies the conditions. |
| 813 | 1 | The arc BC has measure 40° because the equal chords BC and CD span the 80° arc intercepted by BAD. The 80° angle ADC intercepts arc AC of 160°, leaving arc AB of 120°. CP bisects the apex angle of isosceles BCD and is the perpendicular bisector of BD, so PB=PD. Since BDP=BDA=60°, BPD=60°. One submission explicitly labels its boxed 60 in degrees. The other boxes a bare number. |
| 1259 | 2 | Put B at the origin, A=a·u and C=c·v for unit directions with u·v=−1/2. Let b=AC, so b²=a²+ac+c². The angle-bisector theorem gives directions from B₁ to A₁ and C₁ proportional to −u+((c−b)/(a+b))v and ((a−b)/(c+b))u−v. Their dot product times (a+b)(c+b) equals b²−a²−ac−c²=0. Both boxes give the right angle. |
| 1665 | 2 | Both boxes state 60°, matching the supplied key. The source uses a square glyph before ABCD while also stating that angle B is acute and AB<BC. The intended quadrilateral and solution have not been independently established for this row. |

The other four questions produced no decisions. For example, row 1406 explicitly asks the student to convert 2π/3 radians into degrees. Both submissions box a bare 120. A question-aware application can supply a degree rubric. The default replay only sees the key, completion and any choice metadata. Row 1192 has two possible angles in its key.

## Focused benchmark

The 32 exact comparisons use eight rational fractions of a turn. Each supplies a same-unit match, a one-degree difference, a degrees-to-radians match and a cross-unit difference of one full turn. All engines receive the same TeX strings. The mathematical labels come from rational arithmetic. VeriMath used one worker and disabled its reference cache. Each worker warmed once, then graded five timed sweeps. Latencies include parsing both operands. [Benchmark driver](marked_angles.py) · [Raw timing and memory report](marked-angles-results.json)

| Engine | Correct / 32 | False accepts | False rejects | Abstained | Median / p95 | Pairs/s | Peak process MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Previous development build | 0 | 0 | 0 | 32 | 0.6 / 0.7 µs | 1,155,235 | 27.49 |
| Development with marked angles | 32 | 0 | 0 | 0 | 6.65 / 10.0 µs | 143,305 | 27.77 |
| Math-Verify 0.9.0 | 25 | 0 | 7 | 0 | 2.18 / 6.09 ms | 318 | 70.35 |

The prior build returned early on every marked pair. A separate 32-pair control used unmarked fractions and polynomials. Both VeriMath builds got all 32 right. The previous median / p95 was 6.9 / 8.3 µs, and the new result was 6.65 / 7.9 µs on this Windows run. These short, single-host timings vary between runs.

## Reproduce

Build the previous engine at `f893c780d2b7f98d3b5e360892ad1a8853104890` and this change in separate environments with `maturin develop --release --locked`. The previous environment needs psutil. Install the versions from the JSON report in the benchmark environment, including Math-Verify 0.9.0. The replay verifies the digest of the first development shard. [Pinned dataset inputs](stable.md#openr1-all-questions-and-generations)

~~~sh
cargo test --locked -p verimath --test contract marked_angles
python -m pytest -q tests/test_units.py tests/test_trig.py
python -m verimath check-labels examples/marked-angles.jsonl
python benchmarks/marked_angles.py --previous-python /path/to/previous/python --shard data/openr1/all/train-00000-of-00020.parquet --output marked-angles-results.json
~~~
