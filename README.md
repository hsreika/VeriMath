# VeriMath

[![PyPI version](https://img.shields.io/pypi/v/verimath)](https://pypi.org/project/verimath/) [![Apache 2.0 license](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE) [![Verification tests](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml)

VeriMath compares a mathematical answer key with a submission and returns **equivalent**, **different**, or **needs review**. Its Rust engine uses exact arithmetic for supported mathematics and explains why a comparison was undecidable. Use it to grade model responses, build training rewards or audit a dataset.

[Try the live playground](https://hsreika.github.io/VeriMath/) · [Read the API guide](docs/api.md) · [Reproduce the benchmarks](benchmarks/stable.md)

## Get your first verdict

~~~sh
python -m pip install verimath
python -m verimath "1/2" "0.5"
~~~

The command prints this verdict.

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

To try the CLI with uv, run

~~~sh
uvx verimath "1/2" "0.5"
~~~

~~~python
from verimath import verify

assert verify("1/2", "0.5").equivalent is True
assert verify("x < 2", "x <= 2").equivalent is False
assert verify("1", "x/x").equivalent is None
~~~

The inequality endpoints differ at two. Cancelling `x/x` would lose the restriction at zero, so the verifier sends that comparison to review.

## Choose a build

| Environment | Install or run |
| --- | --- |
| Python and CLI | `python -m pip install verimath` · [Python guide](docs/python.md) · [Grade a JSONL file](docs/cli.md) |
| JavaScript and TypeScript | `npm install verimath` · [Node.js guide](docs/node.md) |
| Rust | `cargo add verimath --no-default-features` · [Rust guide](docs/rust.md) |
| Browser or standalone CLI | [Offline checker](docs/browser.md) · [Native downloads](docs/rust.md#run-the-standalone-cli) |

## Supported mathematics

Compare integers, fractions, finite decimals, square roots, univariate polynomials, affine relations and intervals. A question can declare an answer type, unit, choice set or absolute tolerance. Completion grading extracts a final answer from worked text. Conflicting declarations, unsupported expressions and exhausted resource budgets carry structured diagnostics. General calculus and proof grading are outside the supported domain. [Mathematical contract](docs/semantics.md) · [Extraction and resource limits](docs/api.md)

## Integrations

- **Audit data** with [Polars and Parquet](benchmarks/choice-key-review.md) or [Hugging Face Datasets](docs/huggingface-datasets.md).
- **Train with explicit reward policies** using [TRL](docs/python.md#using-trl), [veRL](docs/verl.md) or the [Math-Verify migration adapter](docs/compat.md).
- **Evaluate models** with [lm-eval](docs/lm-eval.md) or [Inspect AI](docs/inspect.md).

## Benchmark evidence

| Published study | Result | What it measures |
| --- | --- | --- |
| OpenR1 v0.1.0, all 456,559 generations | 222,534 decisions (48.74%) | Coverage under the dataset grading rules. The other 234,025 went to review. |
| GSM8K v0.1.0, 5,276 archived responses | 5,261 decisions agreed with supplied labels, 15 abstentions | Agreement with that archive's labels. |
| AQuA v0.1.1, 97,975 rows | Nine groups contained conflicting keys across 20 rows | Literal consistency after resolving shuffled option labels to their texts. |
| 128 repeated fraction and polynomial comparisons | Median 0.322 ms for VeriMath v0.1.0, 140.789 ms for Math-Verify 0.9.0 | Warm serial time on one Windows host. Both engines decided all 16 distinct pairs correctly. |

The full reports include pinned versions, source hashes, independent controls, false acceptances and rejections, tail latency and memory. [Stable comparison and reproduction commands](benchmarks/stable.md) · [AQuA audit](benchmarks/choice-key-review.md) · [Historical measurements](benchmarks/README.md#release-candidate-field-results)

[Contributing](CONTRIBUTING.md) · [Release history](CHANGELOG.md) · [Citation](https://github.com/hsreika/VeriMath/blob/main/CITATION.cff)
