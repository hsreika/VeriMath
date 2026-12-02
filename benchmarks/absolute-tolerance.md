# Absolute error on rational answers

One OpenR1 exercise asks for a trapezoidal approximation to the integral of `1/(x−1)` from 2 to 3 with accuracy 0.01. The dataset key is 0.6956. The model reports 0.70. Their difference is 0.0044. The integral itself equals ln(2), about 0.693147, so 0.70 also meets the requested accuracy against the mathematical value. RC15 accepts the submitted value when the caller supplies `abs_tol="0.01"`. Exact grading rejects it. The verification concerns the final value. [API example](../docs/python.md#grading-with-an-absolute-tolerance) · [Replay the terminal session](../examples/absolute-tolerance.cast)

## Field check

We scanned both pinned OpenR1 all/train shards in physical order. An independent reader using Python's `Fraction` selected a short rational reference and one terminal boxed rational submission. The box had to fill its math delimiters and appear on its own line or follow a recognized submission phrase. The reader permitted a single closed leading reasoning block. At least one of the two values had to be nonintegral. We retained the first eligible generation per distinct question after whitespace normalization. Shard, physical row and generation locate each pair even when UUIDs repeat. The verifier saw the original key and the entire model response. [Selection and scoring code](absolute_tolerance.py) · [Input hashes and results](absolute-tolerance-results.json)

| Policy on 500 distinct questions | Accepted | Rejected | Ungraded |
| --- | ---: | ---: | ---: |
| Exact rational equality | 469 | 26 | 5 |
| Absolute difference at most 0.01 | 474 | 21 | 5 |

All 495 decisions under each policy agreed with independent rational arithmetic. The five abstentions concerned completion extraction. Applying the same tolerance everywhere is a sensitivity check. Of the five decisions it changed, the trapezoidal exercise explicitly requested that bound. The table measures agreement with a supplied numeric key and policy. It cannot establish that a submitted solution is mathematically wrong.

We recomputed six of the 26 naturally different answers from the original questions. Three computations supported the key directly, including enumeration of all 64 possible graphs on four labelled vertices. The meteor-stream calculation supports the key when the meteors overtake the ship and the requested period refers to one stream. The question leaves both points open. Two supported the submission. The mixed-number arithmetic problem evaluates to 1487/225, while its key is 6.62. The lottery probability is exactly 100 divided by the number of ways to choose six of 45 numbers, which gives the model's 5/407253. The key is a decimal approximation. In a separate drain-rate example the model reports 3/4 hour while the key is 45. A caller must reconcile units before numeric grading. A subsequent review covered all 26 disagreements and withheld the meteor question from binary scoring. [Full question review](rational-key-review.md) [Review methods and exact computed values](absolute-tolerance-results.json)

As a separate regression check, the public RC14 Windows wheel and the locally built RC15 Windows wheel produced identical output bytes, stderr summaries and exit codes on the existing 2,048-row JSONL workload with default grading. The reference had 893 matches and 17 mismatches. [Workload and reproduction](diagnostics.md)

## Boundary cost

We took the first 64 distinct keys in the selected order and alternated bounds of 0.01 and 0.0001. For each key we submitted both inclusive endpoints and a value exactly one millionth beyond each endpoint. All three implementations accepted all 128 endpoints and rejected all 128 outside values.

| Method, one sweep of 256 literal pairs | Median | p95 |
| --- | ---: | ---: |
| Public RC14, construct an absolute-value predicate and compare with a prepared true predicate | 2.211 ms | 3.062 ms |
| RC15, call a verifier configured with `abs_tol` | 1.155 ms | 1.635 ms |
| Python `Fraction`, precompute intervals and test numeric literals | 0.799 ms | 1.158 ms |

The Python implementation was fastest on the normalized literal strings. It has the endpoints for every key prepared up front. RC15 also accepts rational arithmetic and full model completions. The two VeriMath paths included building or dispatching the request, parsing, grading and reading the result from Python. Each implementation ran in its own process with one warm-up and 21 measured sweeps. Times exclude process startup, corpus selection and correctness assertions. The p95 is the 20th ordered observation. [Per-sweep measurements](absolute-tolerance-results.json)

## Reproduce

The measured host ran Windows 11 on a Ryzen 7 7840HS with CPython 3.12.16. The candidate was a local Rust 1.100.1 release build. Install RC15 in the driver environment and the public RC14 wheel in a separate environment. Download both pinned shards and supply the baseline interpreter path below. The driver checks both shard digests, recomputes the reviewed examples, and checks each timed sweep against the rational oracle. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet) · [Public RC14 wheels](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.14)

~~~sh
python -m pip install . pyarrow==26.0.1
python benchmarks/absolute_tolerance.py shard0.parquet shard1.parquet --baseline-python PATH_TO_RC14_PYTHON --output local-results.json
~~~
