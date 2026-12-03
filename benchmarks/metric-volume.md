# Cubic volumes on geometry answers

RC58 matched 12 of 14 original responses on seven reviewed OpenR1 volume questions. Public RC57 left all 14 ungraded under the same litre and millilitre rubrics. Both versions sent two answers containing only the choice letter D to review. For each of the 12 new matches, changing the reference by one unit produced a mismatch. [Measured results and row IDs](metric-volume-results.json) · [Watch the CLI comparison](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/metric-volume.mp4) · [Terminal transcript](../examples/metric-volume.cast)

## Independent references

We selected seven questions that specify a metric volume in English or TeX, including a multiple-choice question. We took every generation from those rows. This is a targeted geometry check. The counts describe these questions and responses. The dataset card specifies Apache-2.0. [Pinned OpenR1 dataset](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68)

| Shard / row | Calculation from the question |
| --- | --- |
| 0 / 2317 | The three possible base areas of the box are 120/2, 120/3 and 120/5 m². Their product is the square of the box volume. Its positive square root is 240 m³, or 240,000 L. |
| 0 / 7123 | The third vertex of the second triangular face lies 2 × 12 / 3 = 8 cm from the common edge. Its height over the first face is 8 sin(30°) = 4 cm. The tetrahedron holds 15 × 4 / 3 = 20 mL. |
| 0 / 8558 | The cone has height 48 cm and total area 2304π cm². Solving r² + r√(r² + 48²) = 2304 gives r² = 768. The volume is 12,288π mL. |
| 1 / 1695 | Subtract two from each integer edge length. The 28 cubes with two painted faces give the three residual lengths a sum of 7. The 24 cubes with one painted face give their pairwise products a sum of 12. The only sorted nonnegative triple is (0, 3, 4). The original prism holds 2 × 5 × 6 = 60 mL. An edge length of one would leave no cubes with just one painted face. |
| 1 / 4363 | The pools hold 7.2 m³ each. Water enters A at 0.4 m³/min and moves to B at 0.3 m³/min. A reaches a depth of 0.4 m after 24 minutes, when B holds 7.2 m³. Both responses give option D. The numerical rubric requires an explicit volume. |
| 1 / 10353 | The 2 cm folds leave a base of (13 − 4) × (9 − 4) cm². The box holds 9 × 5 × 2 = 90 mL. |
| 19 / 6262 | The cone unfolds into a semicircle, so the slant height is 2r. Its total area is 3πr² = π cm². Its perpendicular height is 1 cm, giving a volume of π/9 mL. |

One litre is one cubic decimetre. Scaling an edge by ten scales the volume by a thousand. The automated unit tests also compare all pairs of eight volume labels using rational factors expressed in litres. They cover wrong dimensions, missing labels, tolerance boundaries and resource limits. [BIPM definition](https://www.bipm.org/en/committees/cg/cgpm/12-1964/resolution-6) · [Unit tests](../tests/test_units.py)

## Timing and reproduction

On a Windows 11 x64 Ryzen 7 7840HS with CPython 3.12.16, RC57 took 0.074 ms per 14-response sweep and RC58 took 0.139 ms. RC57 returned early on the cubic units. Each version used a separate process, a single worker and a reused verifier for each unit. After one warm-up sweep, the benchmark timed 11 groups of 20 sweeps and reported the median per sweep. The timer includes Python dispatch, reading the full answer and comparing it. It excludes input loading and process startup. The report records each timing and the installed native binary hashes. [Benchmark driver](metric_volume.py) · [Raw measurements](metric-volume-results.json)

Install the candidate and PyArrow 20.0.0 in one environment and public RC57 in another. Supply the pinned all/train Parquet shards in the order shown. The optional JSONL exports replay the same 68,505 full responses under their original rules. All three output hashes matched RC57, including diagnostics. [Export commands](openr1-import.md#all-generations) · [RC57 output hashes](slanted-relations-results.json)

~~~sh
python benchmarks/metric_volume.py shard-0.parquet shard-1.parquet shard-19.parquet --baseline-python /path/to/rc57/python --exports all-0.jsonl all-1.jsonl all-19.jsonl --output volume-results.json
~~~
