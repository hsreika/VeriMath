# Slanted inequalities on model answers

The public RC54 checker accepts `2 ⩽ \boxed{3}` for the scalar key `3`. RC57 sends that response to review. When the complete answer is itself an inequality, RC57 reads `⩽`, `⩾`, `\leqslant` and `\geqslant` as inclusive comparisons. For example, it accepts `[-1,4)` for `-1 \leqslant x < 4` and rejects `(-1,4)` because it excludes −1. [W3C operator names](https://www.w3.org/TR/MathML2/mmlalias.html) · [Recording](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/slanted-relations.mp4)

## Results on OpenR1

Across 68,505 responses, all 33,415 previous decisions retained identical verdict records. RC57 graded 28 additional responses from 13 questions. All matched the solution sets below. Another 165 ungraded responses changed diagnostics. In 68,312 cases the full output record was byte-identical. The replay checks the pinned input and RC56 output digests and compares the RC57 output in order. For every new decision, both the stored key and the complete model response passed the independently derived reference and failed a control that removed exactly one endpoint. [Per-shard results and row IDs](slanted-relations-results.json) · [Replay driver](slanted_relations.py)

| Questions identified by shard and zero-based row | Independent solution |
| --- | --- |
| 0/2098 | Set y = 27ˣ > 0. The inequality becomes (3y − 1)(2y + 1) ≥ 0, so y ≥ 1/3 and x ≥ −1/3. |
| 0/2481 | Simplifying the two inequalities gives x < 4 and x ≥ −1. Their intersection is [−1, 4). |
| 0/4907, 0/10339, 1/357, 1/7395, 19/5962, 19/6212 | A real square root requires a nonnegative radicand. The respective lower bounds are 3/2, 2, −1, 2023, −3 and 2, all included. |
| 0/10146 | Subtracting 5x − 6 from both sides of 5x − 12 ≤ 8x − 6 gives −6 ≤ 3x. |
| 1/1288 | The inner square root requires x ≥ 3/8. The two real cube roots have product 1 − 2x because the radicands multiply to (1 − 2x)³. Their sum t satisfies (t − 1)(t² + t + 6x − 2) = 0. For x > 3/8 the quadratic has negative discriminant. At x = 3/8 both cube roots are 1/2. The entire domain satisfies the equation. |
| 1/2843 | The equality between the absolute value of x + 6 and its negative holds exactly when x + 6 ≤ 0. |
| 19/1920 | Substituting y = 1 − x into y ≤ 2 gives x ≥ −1. |
| 19/4712 | The roots of 4n² − 36n + 45 are 3/2 and 15/2. The allowed integer parts run from 2 through 7, giving [2, 8). |

These 13 questions account for every newly decided pair in the three shards. Accuracy on other OpenR1 questions requires its own review.

## Installed-wheel benchmark

On a Ryzen 7 7840HS laptop running Windows 11 and CPython 3.12.16, the RC57 wheel passed all 274 labelled fixture checks. The public RC54 wheel differed on six checks. Five expected decisions were ungraded and one expected abstention received credit. The fixture hashes, status counts and individual disagreements are in the reports. [RC57 measurements](rc57-suite.json) · [RC54 measurements](rc54-suite.json)

For the shared Python loop over 128 short fraction and polynomial pairs, median times across nine measured sweeps after one warm-up were 0.354 ms for VeriMath, 35.06 ms for SymPy, 92.33 ms for MathHook and 154.91 ms for Math-Verify 0.9.0. The two pinned Math-Verify source trees took 143.77 and 145.32 ms. Each engine reused a 32-entry reference cache and returned the same ordered decisions. For the separate integer-only workload, Python’s `int` comparison took 0.2 µs per pair at the median and VeriMath took 2.0 µs. The RC57 wheel was built with `maturin build --release --locked` and rustc 1.100.1. [Driver and fixture definitions](run.py) · [Full methodology](README.md#reproduce)

## Reproduce the comparison

Install the RC56 and RC57 source builds in separate Python environments. Use CPython 3.12 and PyArrow 26.0.1 in the RC57 environment. Export all generations of the pinned shards 0, 1 and 19 with the OpenR1 importer, then run the command below. [Dataset revision, hashes and export instructions](openr1-import.md#all-generations)

~~~sh
python benchmarks/slanted_relations.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC56_PYTHON --output local-relations.json
~~~

The labelled suite also checks the boxed-operand regression and an endpoint-only mismatch. Its output includes each disagreement with the installed version. [Run the benchmark suite](README.md#run-the-benchmark-suite)
