# VeriMath

![VeriMath](https://raw.githubusercontent.com/hsreika/VeriMath/064c1aa88431ff47ac4a3c8897404c00d346fe49/brand/verimath-compact.svg)


Grade mathematical answers from Python using exact arithmetic in Rust. A verdict distinguishes a match, a mathematical difference and a submission that needs review.

```sh
python -m pip install verimath
python -m verimath "1/2" "0.5"
```

```python
from verimath import verify

assert verify("1/2", "0.5").equivalent is True
assert verify("1/2", "0.6").equivalent is False
assert verify("1", "x/x").equivalent is None
```

Use `Verifier(completion=True)` to grade a worked response, or install `verimath[datasets]` to grade a Hugging Face Dataset with a rule for each question. The verdict includes a status and diagnostic you can keep alongside the original answer. [Python API and grading rules](https://github.com/hsreika/VeriMath/blob/main/docs/python.md) · [Dataset examples](https://github.com/hsreika/VeriMath/blob/main/docs/huggingface-datasets.md) · [Benchmark results](https://github.com/hsreika/VeriMath/blob/main/benchmarks/README.md)
