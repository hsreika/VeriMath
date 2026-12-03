# Exact counterexamples for real solution sets

A teacher grades `t < 2` against `t <= 2`. The answers differ at exactly one value. RC18’s `verimath explain` reports that `t = 2` belongs only to the submitted solution set. Programmatic inspection returns the rational value and a membership flag for each side. [Python API](../docs/python.md#finding-a-counterexample) · [Recorded CLI, tests and benchmark](../examples/membership-witness.cast)

## Field check

We replayed the two previously pinned interval samples from OpenR1. They contain 102 first-generation model responses whose interval notation an independent reader could recognize. The benchmark checks the shard digests, row identifiers and exact reference/completion hashes against the earlier manifests. It grades each complete response against its original key and against a reference constructed to differ from the submission at exactly one endpoint. The question’s declared variable is preserved. [First manifest](openr1-named-intervals-shard0.json) · [Second manifest](openr1-named-intervals-shard1.json) · [Sampling and controls](named-variables.md)

| Workload | Equal | Different | Independently verified points |
| --- | ---: | ---: | ---: |
| 102 original keys and model responses | 100 | 2 | 2 |
| 102 constructed single-point differences | 0 | 102 | 102 |

SymPy checked the reported rational against both original sets for every mismatch. On the first natural disagreement, the reference includes `a = 0` and the model’s interval excludes it. On the second, only the reference includes `x = -1/5`. Each control returned its unique previously recorded distinguishing point. Repeated examples occur in the dataset. This selected sample measures the validity of the reported points against the supplied keys. [Membership flags, coordinates and raw measurements](membership-witness-results.json)

## What the two natural counterexamples establish

In the subset problem, the question defines A by `|x − 2| < a`. At `a = 0`, A is empty, so it is a subset of B. The submitted range excludes zero. B contains `x = 2`, so zero qualifies even if “subset” is read as “proper subset.”

In the logarithmic inequality, substitute `x = -1/5`. The common inner base and the first argument both become 29/25. The second argument is 21/25. Their product is 609/625, the base of the outer logarithm. All logarithms are defined. Writing the inner base as B and the outer base as C, the left side reduces to `log_B(C) × log_C(B) = 1`. The question includes equality, so the key correctly includes this point. These substitutions verify the original exercises at the disputed values. [Exact arithmetic checks](membership_witness.py)

## Cost of inspection

We prepared the references before timing. Each sweep parsed all 204 full candidate responses through the installed Python API. The inspection path also returned structured points on mismatches. After one warm-up we alternated execution order over 51 measured sweeps and checked every verdict and returned point outside the timer. On Windows 11 x64 with a Ryzen 7 7840HS, release-mode Rust and CPython 3.12.16, ordinary verification took **3.372 ms median** per sweep (p95 4.796 ms). Inspection took **3.413 ms median** (p95 6.056 ms). The median of the paired inspection-minus-verification differences was 0.137 ms per 204 responses. [Benchmark driver](membership_witness.py)

## Reproduction

The Python benchmark and JavaScript benchmark below use the same pinned OpenR1 shards and independent set-membership checks.

The local Windows wheel passed 93 Python tests and 88 executable Python documentation examples. Rust passed 13 tests and four documentation examples. AddressSanitizer completed 50,000 fuzz inputs with seed 131.

Install the source checkout with Python 3.12, a Rust toolchain and a native linker. Download the two pinned Parquet files. The script independently evaluates endpoint and interior membership with SymPy 1.14.0. A separate property test checks exact rational witnesses for unions of intervals, including rays, isolated points, touching boundaries and empty sets. [Property and CLI tests](../tests/test_membership_witness.py) · [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install . sympy==1.14.0 pyarrow==26.0.1
python benchmarks/membership_witness.py shard0.parquet shard1.parquet --output local-results.json
~~~

## JavaScript and the browser checker

The locally packed RC60 JavaScript build returned the same six ordinary verdict fields with and without inspection on all 204 cases. SymPy independently confirmed the returned point and its membership on both sides for each of the two original mismatches and all 102 one-endpoint controls. The 100 equivalent pairs returned a null counterexample. [Raw samples, build and input hashes](node-membership-results.json) · [Offline checker recording](https://raw.githubusercontent.com/hsreika/VeriMath/af7957141e70c56f194adc786136c43fec1b9bf8/examples/browser-counterexample.mp4)

On Windows x64 with Node.js 24.22.3, a sweep over 204 responses took 10.97 ms median with reusable grading functions and 11.60 ms with `inspect`. The latter validates the question options on each call. One warmup preceded 31 timed sweeps per method, alternating their order. The inputs were in memory and the harness checked the full returned records outside the timer. These timings cover JavaScript and WebAssembly execution, excluding file I/O and rendering.

Build the Node module, install the Python dependencies above, and run the following command. To measure an installed package, replace `dist/node` with its directory under `node_modules`. [Node build instructions](../docs/node.md#build-from-source)

~~~sh
python benchmarks/node_membership.py shard0.parquet shard1.parquet --module dist/node --output node-results.json
~~~
