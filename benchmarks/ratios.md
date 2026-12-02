# Grading ordered ratios

RC25 grades `1:3:5:7:9` and `2:6:10:14:18` as the same ordered proportions. In the previously reviewed 64-question OpenR1 sample, it now accepts the complete five-part submission at row 78818 when the caller declares a ratio. The input digest matched the recorded review. [Reviewed sample](openr1-review.json) · [API and examples](../docs/python.md#grading-ordered-ratios)

## Field results

The first two pinned OpenR1 `all/train` shards contained 55 distinct whitespace-normalized questions whose text included *ratio*, *proportion* or *odds* and whose key consisted of colon-separated unsigned integers. We took the first generation of the first qualifying row per question, before looking at its outcome. Forty-one submitted a terminal box with readable numeric parts or a quotient. We checked their order and values against the key with Python `Fraction` cross products. The other 14 had a letter, an unfinished response or an annotated equation outside the labelling rule. These represent coverage of this selected cohort. [Selection, oracle and runner](ratios.py) · [Per-question decisions and raw times](ratios-results.json) · [Terminal recording](../examples/ordered-ratios.cast)

| Method on 55 original responses | Matches with key | Differences from key | Ungraded | Decisions without an independent label | Median / p95 per sweep |
| --- | ---: | ---: | ---: | ---: | ---: |
| RC24 default | 0 | 0 | 55 | 0 | 0.021 / 0.024 ms |
| RC25 default | 0 | 0 | 55 | 0 | 0.021 / 0.035 ms |
| RC25 declared ordered ratio | 38 | 3 | 14 | 0 | 0.992 / 1.190 ms |
| Math-Verify 0.9.0 | 38 | 3 | 3 | 11 | 68.873 / 81.209 ms |

Both ratio-capable paths agreed with the independent comparison on all 41 labelled field outputs. With the default configuration VeriMath stopped at the unsupported keys, accounting for the short elapsed times. Math-Verify received keys in TeX math delimiters and completions after removing a closed leading reasoning block. The run disabled string fallback and used its default extraction configuration. Individual decisions on the 11 unlabelled submissions cannot be counted as correct or incorrect.

## What the reversed answers mean

All three numeric differences reverse the order of the parts. These questions illustrate why a training dataset needs an explicit ordering convention.

- **Triangle exterior angles.** Interior angles in the given order are 40°, 60° and 80°. Their supplementary exterior angles are 140°, 120° and 100°. The submission gives their ratio in that order, 7:6:5. The key lists it in ascending order, 5:6:7.
- **Triangle altitude.** Set A=(0,0), B=(1,0), C=(t,1). Since the triangle is acute, 0<t<1. The median from B meets the altitude at height (1−t)/(2−t), below half its height. It must hit the lower trisection point, giving t=1/2. The line from A through the upper trisection point meets BC four fifths of the way from B. The submission's 4:1 follows B-to-C order, and the key gives 1:4. The prompt asks how the line divides BC.
- **Frustum.** From top to bottom the circumferences are 4π, 6π and 9π. Circumference changes linearly with height, so the height segments are in ratio 2:3 from the top, or 3:2 from the bottom. The key and submission choose opposite directions.

## Controlled comparisons and compatibility

We multiplied every part of every key by three, then added one to the last part of a second copy. The declared grader accepted all 55 common rescalings and rejected all 55 perturbations. Math-Verify accepted 49 rescalings and rejected all perturbations. Its six rejected rescalings were the six three-part keys. A separate default CLI replay produced identical output bytes, stderr summaries and exit codes on 2,048 complete OpenR1 responses across RC24 and RC25. The output SHA-256 was `8f658a98f7a8f5342339a26534bad948196a071460d4d6da722fa37c945b42b2`. [Replay workload](diagnostics.md)

## Reproduce

The recorded run used Windows 11 x64, Ryzen 7 7840HS, CPython 3.12.16, Rust 1.100.1 release builds, PyArrow 26.0.1, Math-Verify 0.9.0 and SymPy 1.14.0. Put the RC24 wheel in a second Python environment. Each engine runs in its own process. Keys are cached across rows. After grading both workloads, the runner times 21 complete field sweeps through the Python interfaces. Median and p95 use the 11th and 20th ordered times. Timings exclude interpreter startup, file reads and independent labelling. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet) · [RC24 CI wheels](https://github.com/hsreika/VeriMath/actions/runs/46867982540)

~~~sh
python -m pip install . pyarrow==26.0.1 "math-verify[antlr4_13_2]==0.9.0" sympy==1.14.0
python benchmarks/ratios.py shard0.parquet shard1.parquet --baseline-python PATH_TO_RC24_PYTHON --output local-ratios.json
~~~
