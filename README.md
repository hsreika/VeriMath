<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/readme/banner-dark.svg">
    <img src="brand/readme/banner-light.svg" alt="VeriMath — Mathematics, verified. One half and 0.5 share a point on the number line." width="840">
  </picture>
</h1>

<p align="center">
  <a href="https://hsreika.github.io/VeriMath/">Documentation</a> ·
  <a href="https://hsreika.github.io/VeriMath/checker.html">Playground</a> ·
  <a href="benchmarks/evidence/v0.3.0/README.md">Benchmarks</a>
</p>

<p align="center">
  <a href="https://pypi.org/project/verimath/"><img alt="PyPI version" src="https://img.shields.io/pypi/v/verimath?label=PyPI"></a>
  <a href="https://www.npmjs.com/package/verimath"><img alt="npm version" src="https://img.shields.io/npm/v/verimath?label=npm"></a>
  <a href="https://crates.io/crates/verimath"><img alt="crates.io version" src="https://img.shields.io/crates/v/verimath?label=crates.io"></a>
  <a href="LICENSE"><img alt="Apache 2.0 license" src="https://img.shields.io/badge/license-Apache%202.0-blue"></a>
  <a href="https://github.com/hsreika/VeriMath/actions/workflows/ci.yml"><img alt="Verification CI on main" src="https://github.com/hsreika/VeriMath/actions/workflows/ci.yml/badge.svg?branch=main"></a>
</p>

VeriMath verifies mathematical answers for model evaluation, reinforcement learning and dataset auditing. Its Rust engine uses exact arithmetic and tracks mathematical domains to distinguish equivalent answers, proven differences and comparisons that need review.

## Quick start

~~~sh
python -m pip install verimath
~~~

~~~python
from verimath import verify

half = verify("1/2", "0.5")
edge = verify("x < 2", "x <= 2")
hole = verify("1", "x/x")

assert half.equivalent is True
assert edge.equivalent is False
assert hole.equivalent is None
~~~

The inequalities differ at two. In the last comparison, `x/x` is undefined at zero, so the default verifier returns **needs review**. Applications can keep that outcome separate from a mathematical rejection. [Read a verdict](docs/first-comparison.md)

<a name="choose-a-build"></a>

## Installation

| Use | Install or run |
| --- | --- |
| Python library and CLI | [Python installation guide](docs/install.md) |
| One-off CLI | `uvx verimath "1/2" "0.5"` |
| JavaScript and TypeScript | `npm install verimath` |
| Rust library | `cargo add verimath --no-default-features` |
| Browser | [Try a comparison](https://hsreika.github.io/VeriMath/checker.html) · [Download the offline checker](https://github.com/hsreika/VeriMath/releases/latest/download/verimath-checker.html) |

For worked solutions, the verifier extracts a final answer and flags conflicting conclusions. A question can declare variables, units or a structured answer type. Prepare a reference once to grade repeated submissions under the same rules. [Supported mathematics](docs/mathematics.md) · [API and resource limits](docs/api.md)

## Benchmarks

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/readme/scalar-batch-dark.svg">
    <img src="brand/readme/scalar-batch-light.svg" alt="Median milliseconds per 128 warm scalar comparisons on one Windows host. VeriMath v0.2.0 took 0.292 ms, SymPy adapter 25.707, MathHook 83.136, Math-Verify 87.965." width="680">
  </picture>
</p>

In the v0.2.0 benchmark, each engine compared the same 16 fraction and polynomial pairs eight times per batch. Bars show the median of nine runs. All four engines agreed on those pairs. Their broader grading contracts differ. On a separate sample of 516 complete model responses, v0.2.0 decided four more responses per pass than v0.1.1, with 4.4% lower throughput. [Method and versions](benchmarks/evidence/v0.2.0/README.md#competitor-comparison) · [Raw batch timings](benchmarks/evidence/v0.2.0/v020-comparison.json) · [Response timings](benchmarks/evidence/v0.2.0/v020-workloads.json)

## Research and integrations

VeriMath v0.3.0 decided **228,399 of 456,559 OpenR1 generations (50.03%)**, up from **49.49%** in v0.2.0. Held-out coverage was **45.27%**. Coverage counts matches and proven differences. A stored key can still be wrong. Use VeriMath with Hugging Face Datasets, Polars, TRL, veRL, lm-eval or Inspect AI. [OpenR1 evaluation](benchmarks/evidence/v0.3.0/README.md) · [Integration guides](docs/integrations.md)

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md) · [Citation](https://github.com/hsreika/VeriMath/blob/main/CITATION.cff) · [License](LICENSE)
