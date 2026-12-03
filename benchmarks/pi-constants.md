# Grading exact answers that contain π

<span id="grading-exact-answers-that-contain"></span>

Three of the 11 known matching answers that RC18 abstained on in the stratified OpenR1 review contained π. RC19 accepts all three, bringing coverage from 25 to 28 decisions among 64 original submissions. All 28 agree with the prior labels. Eight labelled matches and all 28 unlabelled responses remain ungraded. We used this sample to choose the feature. [Prior labels](openr1-review.json) · [RC18 replay](openr1-reviewed-rc14-rc18.json)

## Two additional shards

We replayed the first 1,024 original generations from each of two pinned OpenR1 all/train shards through the RC18 and RC19 wheel CLIs. The 910 prior decisions kept their statuses. RC19 decided ten more answer pairs. An independent SymPy parse of the reference and final boxed expression confirmed exact equality for nine and exact inequality for one. We reassigned each of the nine matching submissions to a different reference on the same shard, verified the mathematical difference with SymPy, and graded the complete original response. All nine received a mismatch. [Row identifiers and results](pi-constants-results.json)

The exact difference deserves a closer look. A circle-geometry problem gives a reference of `0.0123`. The model submitted `4 - 2√3 - π/6`, about `0.01229960926394654`. This rounds to the reference at four decimal places. The question gives no rounding instruction. Taking the diameter endpoints as A = (1, 0) and C = (−1, 0) puts B at (√3/2, 1/2). Line CB meets the tangent at D = (1, 4 − 2√3). The segment AD has length 4 − 2√3 and the arc AB has length π/6. Their unsigned difference is exactly the submitted expression. A reward policy that penalizes the exact mismatch would penalize a correct geometry answer. With an explicit absolute tolerance of 0.00005, RC19 abstains because this mode accepts rational operands. [Dataset at the evaluated revision](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68)

## Scalar timing

| Warm Python API, five fixed pairs | Median µs per pair | p95 µs per pair |
| --- | ---: | ---: |
| VeriMath RC19, reference cache disabled | 10.38 | 16.72 |
| SymPy 1.14, `sympify` both strings and `simplify` the difference | 6,448.77 | 9,861.70 |

Each round graded the same three equalities and two inequalities. The table summarizes the mean per pair in each of 20 timed rounds after four warm-ups. Both implementations read the original strings every round and returned the expected decision. SymPy uses rational decimal conversion and its usual internal caches. Its general simplifier and VeriMath's bounded exact grammar have different scopes. The measurements used Windows 11 x64, Ryzen 7 7840HS, CPython 3.12.16 and an optimized Rust wheel. [Benchmark implementation](pi_constants.py) · [Terminal recording](../examples/pi-constants.cast)

## Reproduce

Install the candidate wheel in one environment with SymPy 1.14.0, Lark and PyArrow, and install RC18 in another. Pass the two all/train Parquet shards in order. The driver verifies their SHA-256 digests before grading them. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python benchmarks/pi_constants.py train-00000-of-00020.parquet train-00001-of-00020.parquet --baseline-python path/to/rc18/python --output pi-results.json
python benchmarks/review_openr1.py --choices
~~~
