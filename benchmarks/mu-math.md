# How often does a wrong numerical answer earn credit?

The public RC33 wheel graded eight university mathematics questions that specify an absolute error. Of the 32 complete model responses, 15 submitted a number outside the requested tolerance. VeriMath with a certified reference interval rejected three of those and abstained on twelve. It accepted six of the seventeen numerically correct submissions and abstained on eleven. Coverage was 9/32. This small, selected sample supports a count of observed errors. It cannot establish a general false-credit rate. [Runnable grading example](../examples/bounded_reference.py) · [27-second terminal recording](../examples/bounded-reference.cast)

## The cost of using an approximate answer key

A question requests the cube root of 30 to within 0.001. The published key is 755/243. One model submitted 3.108, which is about 0.001004 away from that key. The true root lies between 3.10723 and 3.10724, as cubing those rationals confirms. The submission therefore satisfies the question. The example prepares both endpoints with the requested tolerance. If both accept, every possible reference accepts. If both reject and the endpoint acceptance intervals overlap, every possible reference rejects. A disagreement leaves the grade undecided. [How to use certified bounds](../docs/python.md#when-the-reference-is-approximate)

| Grader on 32 complete responses | Correct credits | Wrong credits | Correct rejections | Wrong rejections | Abstentions | Median / p95 (ms per 32) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| VeriMath, exact published key | 3 | 0 | 3 | 3 | 23 | 0.090 / 0.171 |
| VeriMath, tolerance around published key | 5 | 0 | 3 | 1 | 23 | 0.091 / 0.158 |
| VeriMath, tolerance with certified bounds | 6 | 0 | 3 | 0 | 23 | 0.142 / 0.230 |
| Math-Verify, upstream comparison with published key | 4 | 0 | 15 | 13 | 0 | 258.435 / 322.907 |
| Math-Verify extraction, SymPy comparison with certified bounds | 16 | 8 | 7 | 0 | 1 | 69.980 / 73.718 |

Each row is scored against the mathematical accuracy requested in the question. The first and fourth configurations use their usual comparison against the supplied key. The second, third and fifth apply the requested tolerance. The fifth is a custom comparison. In each of its eight wrong credits, Math-Verify extracted the root being approximated from the response. The model’s own numerical approximation was outside tolerance. The results file includes every extracted expression for that configuration. [Decisions, transcriptions and measurements](mu-math-results.json)

To isolate comparison from extraction, we also graded a transcription of each final number or arithmetic expression. Exact equality rejected 12 acceptable submissions. Applying the question’s tolerance around the published key rejected one acceptable submission. The certified bounds accepted all 17 acceptable values and rejected all 15 outside tolerance. These are grades for transcribed answers. The complete-response coverage is shown above.

## Recognizing approximate submissions

With a positive absolute tolerance, the RC36 source build recognizes explicit submissions such as `The result is approximately 3.01.` We replayed the same eight questions with the same independently certified bounds and all 32 original responses. Five abstentions became decisions. RC36 credited three acceptable answers and rejected two wrong ones. Of the 18 remaining abstentions, eight submitted values within tolerance and ten submitted values outside it. [Usage](../docs/python.md#reading-an-approximate-submission) · [12-second terminal recording](../examples/approximate-answers.cast)

| Source build | Correct credits | Wrong credits | Correct rejections | Wrong rejections | Abstentions | Median / p95 (ms per 32) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| RC35 | 6 | 0 | 3 | 0 | 23 | 0.152 / 0.327 |
| RC36 | 9 | 0 | 5 | 0 | 18 | 0.208 / 0.397 |

The two newly rejected responses gave 0.32923 and 0.32929 for an integral whose value is approximately 0.32926343. Both miss the requested 0.00001 accuracy. The paired run used CPython 3.12.16 on the same Windows machine described below. Each version ran in its own process with prepared references, one warm-up and 51 measured sweeps. The samples include Python calls, completion extraction and both endpoint comparisons where relevant. RC36 spent more time per sweep and graded more responses. [Per-response changes and all timings](approximate-answers-results.json)

We also checked the other 1,052 responses in the pinned test split. A common reference of zero and a tolerance of 0.01 let us find changes in which submissions yielded a numerical decision. One new decision and one diagnostic change appeared. We independently solved the problem behind the new decision. Integrating the sum of the two cube roots over the rectangle [1,27] × [1,2] gives 81/2 + 39 times the cube root of 2, or approximately 89.636921. RC36 read the submitted 71.53 and rejected it against bounds on the integral. The authors also label the solution incorrect. The common probe does not measure accuracy on the other questions.

Across three pinned OpenR1 shards, RC35 and RC36 produced identical verdict records on all 33,770 responses with the default rubric and again with a fixed tolerance of 0.01. This second pass measures compatibility under a shared policy. [OpenR1 inputs and verdict hashes](parallel-jsonl-results.json)

To replay the comparison, build this checkout in the active Python environment with `pyarrow==26.0.1`. Install RC35 in a second environment from [the baseline commit](https://github.com/hsreika/VeriMath/tree/58576453e72a51d62049c1d13ff9d56b6372894e). Use the pinned Parquet file linked below.

~~~sh
python benchmarks/approximate_answers.py mu-math.parquet --baseline-python PATH_TO_RC35_PYTHON --output local-approximate-answers.json
~~~

## Independent labels and provenance

Toloka’s μ-MATH test split has 271 problems with four model responses per problem. Its authors combined formal checks and expert review to label the solutions. We selected every problem whose statement contained the word “accuracy” or the phrase “estimate error”, ignoring case. All eight give a numerical tolerance and a single scalar key. We kept all four original responses to each question, including unboxed submissions. The harness checks the Parquet file’s SHA-256. Toloka licenses the data fields under MIT except for model outputs, which carry the originating models’ terms. This repository records short numeric transcriptions, output hashes and grades. [Pinned dataset and licensing](https://huggingface.co/datasets/toloka/mu-math/tree/c3d791bc7be33bf73a1ae5d8c3084a820cb580c4) · [Chernyshev et al., U-MATH](https://aclanthology.org/2025.gem-1.77/)

We bounded five positive integer roots by raising rational endpoints to the required power. The three remaining targets are the sine series at 1, the integral of exp(−x²/3) from 0 to 1/3, and the integral of (1+x³)^(1/5) from 0 to 1/2. Their integrated or original series have decreasing, alternating tail terms. Two consecutive partial sums enclose each result. We rounded the bounds outward to a grid of 10⁻¹² and compared the transcriptions using Python fractions, independently of both graders. [Calculations and transcription table](mu_math.py)

Four of the 32 numeric labels differ from the published solution labels. For the cube root of 30, the dataset credits 3.101 and rejects 3.108. The numeric bound gives the opposite grades. For the fifth-root integral, two responses marked wrong end with values within 0.01 of the integral. That question also requires a guaranteed approximation using a power series. This benchmark grades only the numerical result. Both sets of labels and all four disagreements are preserved in the results file.

## Reproduce

Run from this checkout using CPython 3.12. Download the [pinned Parquet file](https://huggingface.co/datasets/toloka/mu-math/resolve/c3d791bc7be33bf73a1ae5d8c3084a820cb580c4/data/test-00000-of-00001.parquet) as `mu-math.parquet`.

~~~sh
python -m pip install --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.33 verimath==0.1.0rc33
python -m pip install pyarrow==26.0.1 "math-verify[antlr4_13_2]==0.9.0" latex2sympy2-extended==1.11.0 sympy==1.14.0
python examples/bounded_reference.py
python benchmarks/mu_math.py mu-math.parquet --math-verify --output local-results.json
~~~

The run used Windows 11 x64 build 26200, an AMD Ryzen 7 7840HS and CPython 3.12.16. Each configuration ran one warm-up and 51 timed sweeps. Median and p95 are the 26th and 49th ordered times. Timings include extraction, Python calls and decisions. Data loading, reference preparation and computing labels occur before timing. The upstream comparison uses Math-Verify’s default extraction configuration and numeric comparison, with string fallbacks and signal-based timeouts disabled. The custom SymPy comparison requires one extracted real algebraic expression and treats its printed decimal literals as exact rationals. The configurations have different coverage and semantics. [Benchmark driver](mu_math.py) · [Individual timing samples](mu-math-results.json)
