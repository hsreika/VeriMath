# Grading exact submissions against rounded keys

A unit-circle problem in OpenR1 gives the decimal key `0.0123`. Its exact answer is `4 − 2√3 − π/6`. With a rubric specifying an absolute tolerance of `0.00005`, RC20 accepts the original model submission. With `0.0000001`, it rejects it. Exact equality still finds a difference. The rubric author supplies the tolerance. [Geometry derivation](pi-constants.md#two-additional-shards) · [Python examples](../docs/python.md#grading-with-an-absolute-tolerance)

## Original model answers

We scanned generation zero of every row in two pinned OpenR1 all/train shards. Among 22,514 rows, 347 had plain decimal keys of at most twelve digits on each side of the decimal point. Five of those had a single final boxed answer containing π or a square root that the independent extractor and parser could read. The benchmark assigned each of the five a tolerance of half a unit in the key's final decimal place. This experimental rubric measures rounded-key agreement. It does not establish which rounding rules the questions intended.

| Key | Exact submission | Absolute tolerance | RC19 | RC20 |
| --- | --- | --- | --- | --- |
| 0.0123 | 4 − 2√3 − π/6 | 0.00005 | Ungraded | Within |
| 3.14159265 | π | 0.000000005 | Ungraded | Within |
| 539.53 | 225√23/2 | 0.005 | Ungraded | Within |
| 230.61 | 7√145 + 8√85 + 9√65 | 0.005 | Ungraded | Within |
| 7.48 | 2√14 | 0.005 | Ungraded | Within |

VeriMath graded the complete original responses. The independent check parsed the final boxes through SymPy's Lark grammar and evaluated the resulting expressions with Arb at 640 bits. All five Arb intervals lay inside their respective tolerance bands. The five original examples contain no outside case. [Row IDs, package versions and results](certified-tolerance-results.json) · [Arb real-ball arithmetic](https://python-flint.readthedocs.io/en/latest/arb.html)

## Boundary controls and cost

We constructed 96 constants containing radicals and signed powers of π. For each, Arb identified the two adjacent decimal grid points at 3, 9, 24 or 60 decimal places. We compared the exact expression first to the lower grid point and then to the point two units above it, with a tolerance of one grid unit. VeriMath accepted all 96 inside cases and rejected all 96 outside cases. The test suite separately checks exact endpoint cancellation, negative values, conversion to a declared unit, precision exhaustion and refinement beyond 256 bits.

| Warm route | Median µs per pair | p95 µs per pair |
| --- | ---: | ---: |
| VeriMath Python API, parsing both operands | 34.29 | 48.42 |
| Arb, constructing the expression from typed coefficients | 6.43 | 9.64 |

The Arb route was faster on these controls. It received the coefficients, radicand and exponent separately, while VeriMath received expression strings. Both received decimal keys and tolerances. We measured 20 complete passes after four warm-ups, with the VeriMath reference cache disabled. Each table entry summarizes the mean per pair in a pass. These measurements used a Ryzen 7 7840HS, Windows 11 x64, CPython 3.12.16, python-flint 0.9.0 and a Cargo release build.

In a one-step CPU GRPO run, the exact circle answer received an advantage of +0.5, changing the π divisor from six to five yielded −0.5, and an undeclared variable yielded zero. The optimizer changed the model weights. [Trainer example](../examples/trl_cpu_smoke.py) · [Terminal recording](../examples/certified-tolerance.cast)

## Reproduce

Install RC20, python-flint 0.9.0, PyArrow 26.0.1, SymPy 1.14.0 and Lark in a Python 3.12 environment. Install the RC19 wheel in a second environment. The driver verifies the SHA-256 of both shards before grading. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python benchmarks/certified_tolerance.py train-00000-of-00020.parquet train-00001-of-00020.parquet --baseline-python path/to/rc19/python --output tolerance-results.json
python -m pytest -q tests/test_certified_tolerance.py
python -m examples.trl_cpu_smoke --rounded-key
~~~

The final command uses the optional [CPU training dependencies](../CONTRIBUTING.md).
