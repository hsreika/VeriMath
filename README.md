# VeriMath

<picture><source media="(prefers-color-scheme: dark)" srcset="brand/verimath-wordmark-dark.svg"><img src="brand/verimath-wordmark-light.svg" alt="VeriMath" width="265"></picture>

Verify mathematical answers with exact arithmetic, explicit domains and three outcomes: **equivalent**, **different**, or **needs review**. The Rust engine runs in Python, JavaScript, a native CLI and the browser. Applications can retain the reason, source position and counterexample for each verdict.

[Documentation](https://hsreika.github.io/VeriMath/) · [Live playground](https://hsreika.github.io/VeriMath/checker.html) · [Frozen release benchmarks](benchmarks/release-020.md)

[![PyPI version](https://img.shields.io/pypi/v/verimath)](https://pypi.org/project/verimath/) [![Apache 2.0 license](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE) [![Verification tests](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml)

## Get your first verdict

~~~sh
python -m pip install verimath
python -m verimath "1/2" "0.5"
~~~

The CLI returns the structured verdict.

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

For a one-command trial with uv:

~~~sh
uvx verimath "1/2" "0.5"
~~~

~~~python
from verimath import verify

assert verify("1/2", "0.5").equivalent is True
assert verify("x < 2", "x <= 2").equivalent is False
assert verify("1", "x/x").equivalent is None
~~~

The second comparison differs at two. The third submission is undefined at zero. [Tutorial](docs/first-comparison.md) · [API reference](docs/api.md)

## Choose a build

| Environment | Install or run |
| --- | --- |
| Python and CLI | `python -m pip install verimath` · [Python guide](docs/python.md) · [Grade a JSONL file](docs/cli.md) |
| JavaScript and TypeScript | `npm install verimath` · [Node.js guide](docs/node.md) |
| Rust | `cargo add verimath --no-default-features` · [Rust guide](docs/rust.md) |
| Browser or standalone CLI | [Offline checker](docs/browser.md) · [Native downloads](docs/rust.md#run-the-standalone-cli) |

## Supported mathematics

The v0.2.0 candidate adds bounded multivariate polynomial, rational-function, radical, complex, logarithmic, interval, periodic-set and matrix comparisons. Some require a question-supplied rubric. Exact units and variable domains matter. General proof grading and arbitrary symbolic calculus remain outside the contract. Unpinned installations fetch the published version. [Mathematical contract](docs/semantics.md) · [Supported domains](docs/mathematics.md) · [Migration guide](docs/migration-020.md)

## Benchmark evidence

| Pinned study | Result | Interpretation |
| --- | --- | --- |
| OpenR1, all 456,559 generations | v0.2.0 candidate 225,973 decisions (49.49%); v0.1.1 222,534 (48.74%) | Coverage under the original question rubrics. The candidate abstained on 230,586 responses. |
| Complete responses, 516-item development sample | Median 11.25 µs, p95 33.75 µs per candidate call | One Windows host, warm serial calls. Dataset I/O excluded. |
| AQuA, v0.1.1, 97,975 rows | Nine groups contained conflicting keys across 20 rows | Consistency after resolving shuffled option labels to their texts. |

A match with a stored key does not establish that the key solves the question. [Replay, independent checks and competitor comparisons](benchmarks/release-020.md) · [AQuA audit](benchmarks/choice-key-review.md) · [Historical studies](benchmarks/stable.md)

## Integrations

Grade datasets with Hugging Face or Polars. Use structured results in TRL, veRL, lm-eval and Inspect AI, and check the Math-Verify adapter’s supported arguments before migrating. [Integration guides](docs/integrations.md)

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md) · [Citation](https://github.com/hsreika/VeriMath/blob/main/CITATION.cff) · [Apache 2.0](LICENSE)
