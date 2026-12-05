# Exact comparisons of labelled physical quantities

VeriMath can now verify that `36 kilometers per hour` and `10 meters per second` represent the same speed. Each operand must supply a written unit name or an upright TeX unit. The magnitude and conversion factors are exact. Automatic grading sends different magnitudes, missing units and different dimensions to review. A question can specify its unit and tolerance when it calls for a numerical rejection or an approximate answer. [Mathematical semantics](../docs/semantics.md) · [34 labelled examples](../examples/measured-quantities.jsonl) · [Recorded CLI session](../examples/measured-quantities.cast)

## What changed on OpenR1

The preceding development build decided 218,708 of 440,433 generations. This change adds **24 matches across 17 distinct prompts**, for **218,732 decisions**. Every earlier definitive decision kept its verdict. Changes between abstention categories are counted separately in the transition log. The held-out prompts remain reserved for frozen evaluation. [Development counts and binary hashes](measured-quantities-development.json) · [Milestone ledger](v0.2.0.md)

For each new decision, a separate Python reader located the submitted measurement, checked the dimension, converted both operands using rational factors and established exact equality with SymPy. Controls changed the reference magnitude, removed its unit and inserted a conflicting declaration. All three mutations had to produce an abstention. These checks establish equivalence to the stored key. [Independent reader and controls](measured_quantities.py)

Several source questions also admit short independent solutions.

| Development prompt | Calculation from the question |
|---|---|
| `90dc4303f83c` | A train moving at 100/3 m/s travels 1,000 m in 30 s. Subtracting the 400 m train gives a tunnel length of 600 m. |
| `ce6db8d7b96e` | A cone with slant height 13 cm and lateral area 65π cm² has radius 5 cm. Its height is √(13² − 5²) = 12 cm. |
| `ddf84ab25b6e` | Lateral area 20π cm² and slant height 5 cm give radius 4 cm and height 3 cm. The volume is 16π cm³. |
| `8be42f6b2120` | A 54° sector of radius 20 cm has area (54/360) × π × 20² = 60π cm². |

Two frustum prompts give edge lengths and capacity. The stored depth of 75 cm follows for square bases. The text does not specify their shape. A hexagon prompt also refers to a figure absent from the stored text. Unit equivalence alone cannot settle those source ambiguities.

## Why bare symbols stay in review

An earlier screen supplied the unit inferred from the reference to an experimental grader. It returned 294 matches and 10 mismatches across 168 prompts. These 304 hypothetical decisions are excluded from the coverage ledger. For example, prompt `fd9beeadc094` explicitly defines *m* as a positive integer. Reading `6m` and `8m` as lengths changes the mathematics. The release protocol supplies no such unit. [Screen and binary hash](physical-unit-screen.json) · [Screen implementation](physical_unit_screen.py)

## Focused performance and reproduction

On 32 independently constructed length, time, area and speed conversions, the candidate accepted all 32. The previous build abstained on all 32. Math-Verify 0.9.0 rejected all 32 under the pinned LaTeX comparison configuration. These examples are all positive equivalences. Candidate median latency was 4.1 µs and p95 was 6.3 µs on this host. On 32 balanced polynomial controls, median throughput across four interleaved fresh processes per build was 123,514 pairs/s before and 118,515 after, a decrease of 4.0%. [Timings and outcomes](measured-quantities-timing.json) · [Independent rational-scale tests](../tests/test_units.py)

Both builds also agreed on all 260 generations in the first 128 development questions and all 68 labelled extraction controls. Median/p95 latency on those short controls was 2.5/5.1 µs before and 2.3/4.5 µs after. The timing programs measure these particular workloads on one machine. [Completion control measurements](measured-quantities-completions.json)

Install the build from `3966a1a` and the candidate in separate Python environments. Use the pinned dataset and research dependencies. Keep full response text in an untracked local file. [Dataset and environment](stable.md)

~~~sh
python -m verimath check-labels examples/measured-quantities.jsonl
python -m pytest -q tests/test_units.py
OLD_PYTHON benchmarks/physical_unit_screen.py DATA --output screen.json
python benchmarks/measured_quantities.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/measured_quantities.py DATA --previous-python OLD_PYTHON --timing --output timing.json
python benchmarks/boxed_operands.py --baseline-python OLD_PYTHON --candidate-python PYTHON --shard DATA/train-00000-of-00020.parquet --questions 128 --rounds 51 --output completion-controls.json
~~~
