# Exact special-angle trigonometry

The v0.2 development engine evaluates sine, cosine and tangent at integer multiples of 15° or π/12. It decided all 140 labelled scalar comparisons below. A full replay found **zero additional OpenR1 decisions** over the preceding development milestone. [Mathematical contract](../docs/semantics.md#exact-trigonometric-angles-on-the-v02-development-branch) · [Recorded CLI examples](../examples/exact-trig.cast)

## Mathematics and acceptance criteria

Reduce the exact rational coefficient of π modulo a full turn, or reduce an explicitly marked degree literal modulo 360. Fold the sine index into the first quadrant and use the seven exact values there. Cosine shifts the index by a quarter turn. Tangent divides by the cosine after checking for a pole. The Rust evaluator reuses the existing bounded radical arithmetic. Unsupported angles and mixed degree notation abstain. [NIST special-angle table](https://dlmf.nist.gov/4.17#T1) · [Definitions and periodicity](https://dlmf.nist.gov/4.14)

The benchmark generates labels independently by rotating the unit vector through 24 exact steps. The rotation uses the sine and cosine of 45° − 30°, with symbolic square-root arithmetic. For each defined sine, cosine and tangent, the generator pairs the function call with its exact value and with that value plus 1/101. The two tangent poles have separate tests for abstention. The property tests also compare signed angles spanning up to 10⁶⁵ full turns with SymPy's exact special values, and cover malformed text, resource limits and boxed operands. [Label generator](trig.py) · [Property and boundary tests](../tests/test_trig.py) · [Cross-language fixtures](../fixtures/contract.json)

## Comparative measurements

Each engine received the same 70 equal and 70 unequal LaTeX pairs. Both operands were parsed for every call. Each engine ran in a separate Python 3.12.16 process on Windows x86-64. One complete warm-up preceded three timed sweeps over the same deterministic shuffle. Outcome counts refer to the 140 distinct pairs. Latency includes both parsers and the comparison. Throughput uses median sweep time. Peak resident memory includes the interpreter and loaded libraries. Library-internal caches used their defaults. [Machine-readable measurements](trig-comparison.json)

| Engine | Correct | False accepts | False rejects | Abstained | Pairs/s | Median µs | p95 µs | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| VeriMath v0.1.1, public wheel | 0 | 0 | 0 | 140 | 220,368 | 3.8 | 9.1 | 27.70 |
| VeriMath v0.2 development | 140 | 0 | 0 | 0 | 93,897 | 10.4 | 15.3 | 27.64 |
| Math-Verify 0.9.0 | 140 | 0 | 0 | 0 | 95.3 | 10,792 | 14,615 | 72.30 |
| MathHook 0.1.4 | 22 | 0 | 0 | 118 | 856 | 1,164 | 1,480 | 30.84 |
| SymPy 1.14.0, Lark LaTeX parser | 140 | 0 | 0 | 0 | 9.5 | 97,032 | 162,917 | 69.23 |

These numbers characterize short special-angle strings on one machine. The stable wheel's timing measures abstention. Math-Verify received dollar-delimited input with string fallback disabled. The MathHook adapter reports equality when the simplified difference is zero, inequality for a signed numeric difference, and otherwise abstains. MathHook can simplify radicals to floating point. For SymPy's Lark parser the adapter substitutes a reserved symbol for the π token, restores π and then simplifies. The benchmark includes that work. VeriMath disabled its reference cache.

## Dataset replay

On the 440,433 development generations, 19 previously unsupported inputs reached a parse failure and one reached an inconclusive result. No development or held-out generation gained or lost a mathematical decision. The held-out partition had 16,126 generations and no status change. Development and held-out totals together remain 222,751 decisions out of 456,559, or 48.79%. Dataset labels do not establish mathematical correctness. The boxed-argument false acceptance has a direct completion fixture. The replay found no changed decisions attributable to it. [Row-by-row status transitions](trig-transitions.json) · [Per-shard hashes and diagnostics](trig-replay.json) · [Prior milestone](fraction-root-replay.json)

## Reproduce

Install the public `verimath==0.1.1` wheel into a separate Python environment with `psutil==7.2.2`. Build this checkout in release mode in the active environment and install the benchmark dependencies recorded in the comparison. For the row comparison, build the previous development commit `dd712bd614ece58fd8fac45484a4542592ab70d0` into a third environment and install `pyarrow==26.0.1` there. The comparison verifies the pinned shard digests and the previous status histogram for each partition. [Dataset download and partition procedure](stable.md#openr1-all-questions-and-generations)

~~~sh
python benchmarks/trig.py --baseline-python /path/to/stable/python --output comparison.json
python benchmarks/openr1_full.py data/openr1/all --output full.json
python benchmarks/openr1_compare.py data/openr1/all --baseline-python /path/to/previous-development/python --baseline-report benchmarks/fraction-root-replay.json --review development-only.jsonl --output transitions.json
~~~
