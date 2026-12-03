# Grading polynomial coefficients as written

A student can write `2x^2+4` or `.5n` using the variable declared by the question. RC23 grades those expressions directly. RC22 required an explicit multiplication sign. On 30 selected OpenR1 submissions, RC23 found **28 matches and two differences** against the supplied keys. Independent collection of rational coefficients agreed with all 30 decisions. [Python usage](../docs/python.md#declaring-the-problems-variable) · [Per-row labels and timings](literal-coefficients-results.json) · [Terminal recording](../examples/literal-coefficients.cast)

## What the two differences mean

- **Reflecting a graph.** The model submitted `2-x`. The key gives `3x-2`. Reflecting a point `(u,u)` on the line `y=x` across the vertical line `x=1` sends it to `(2-u,u)`. The reflected graph is therefore `y=2-x`. VeriMath correctly distinguished two polynomials, and the model answered the geometry question correctly. This row needs an answer-key correction before the verdict can be used as a training reward.
- **A two-colour problem.** The key gives `n^2+n-1` and the model gives `4n-3`. For `n=3` these predict 11 and 9. Enumerating all red/green colourings of the integers 1 through 10 finds two that avoid a monochromatic triple of summands and its sum. At 11, all 2,048 colourings contain one. Summands may repeat. This establishes the minimum of 11 for this instance and refutes the submitted general formula. [Enumeration and field selector](literal_coefficients.py)

## Sample and controls

The selector scans the first two pinned OpenR1 `all/train` shards in physical order. It retains the first qualifying generation per distinct whitespace-normalized question. The key must name a single variable. The letters e, i and j are excluded to avoid interpreting exponential or complex notation as real indeterminates. Both the key and the single terminal box must be flat sums of short rational-decimal monomials, with a compact coefficient on at least one side. The independent reader groups signed coefficients by exponent using Python’s `Fraction`. VeriMath receives each original answer key and the entire, unedited completion. The report includes source coordinates, completion hashes and every label.

For each response the driver also sets the key to the submitted polynomial plus one. RC23 rejected all 30 of these controlled differences. On a separate replay of 2,048 existing completions, one former abstention became a correct match on `4x-1`. One diagnostic moved from the key `6x-9` to the submission `y=6x-9`, which introduces an undeclared second variable. The other 2,046 rows were byte-identical. All 1,000 rows in the earlier rational workload were byte-identical. [Mixed replay](diagnostics.md) · [Rational workload](absolute-tolerance.md)

## Timings

Median elapsed time for all 30 original completions on Windows 11 x64, Ryzen 7 7840HS and CPython 3.12.16. Each method uses a release wheel, one verifier per declared variable, one worker, one warm-up and 15 measured passes through the Python API.

| Version and notation | Matches / differences / ungraded | Median per 30 |
| --- | --- | ---: |
| RC22, original text | 0 / 0 / 30 | 0.077 ms |
| RC22, explicit multiplication inserted in key and terminal box | 28 / 2 / 0 | 0.695 ms |
| RC23, original text | 28 / 2 / 0 | 0.792 ms |
| RC23, same explicit spelling | 28 / 2 / 0 | 0.800 ms |

RC22's shortest time reflects abstention on all inputs. These timings exclude dataset selection and the construction of explicit spellings. They measure this selected sample on one host.

## Reproduce

Install an RC23 release-mode wheel or the current checkout with Python 3.12. Keep RC22 in a separate environment for comparison. Download the two pinned shards, then run the command below. The driver verifies both input hashes. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install pyarrow==26.0.1
python benchmarks/literal_coefficients.py shard0.parquet shard1.parquet --baseline-python /path/to/rc22/python --output results.json
~~~

## Factored polynomials

In RC38, a student can submit `(x-3)(x+3)` to a question whose key is `x^2-9`. The same parser accepts `3(t-1)` for a question that declares the variable `t`. It leaves `1/2(x+1)` undecided because the denominator is ambiguous. A polynomial match checks equality of values. A teaching rubric that asks students to show a particular factorization still needs to assess that form. [Syntax and resource limits](../docs/semantics.md#factored-polynomials) · [17-second terminal recording](../examples/factored-polynomials.cast)

### External algebra comparisons

Khan Academy publishes expected match and mismatch labels for KAS, the algebra system used in its exercises. We used every active comparison in the form-insensitive part of its pinned comparison suite. The driver expands the three tables, removes duplicate ordered pairs and retains both members of a reversed pair. This yields 110 expected matches and 34 expected differences. The separate same-form assertions answer a different question. The source is MIT-licensed and the benchmark reads it from a local download. These are maintained test cases, so the counts describe that suite rather than the frequency of errors on student submissions. [Original cases](https://github.com/Khan/perseus/blob/8dab55af07eb90ef1a0696b5dd54efafbd17dc7a/packages/kas/src/__tests__/comparing.test.ts) · [KAS and licensing](https://github.com/Khan/perseus/tree/8dab55af07eb90ef1a0696b5dd54efafbd17dc7a/packages/kas)

| Engine | Accepted with the label | Rejected with the label | Accepted against the label | Rejected against the label | Ungraded |
| --- | ---: | ---: | ---: | ---: | ---: |
| KAS 3.1.1 | 110 | 34 | 0 | 0 | 0 |
| VeriMath RC37 | 28 | 8 | 0 | 1 | 107 |
| VeriMath RC38 | 30 | 8 | 0 | 1 | 105 |

The two new matches are an equality of expanded polynomial products and a linear equation with a parenthesized factor. The one label disagreement is the same in both VeriMath versions. The operands on line 225 differ by exactly 10^187. KAS accepts them under its numerical comparison, while VeriMath's exact policy rejects them. The ungraded cases include multiple variables, trig functions and variable exponents. KAS reproduced its own labels on all 51 timed passes. [RC37 results](kas-rc37-results.json) · [RC38 and KAS results by source line](kas-results.json)

| End-to-end workload | VeriMath RC38 median / p95 | KAS 3.1.1 median / p95 |
| --- | ---: | ---: |
| 144 pairs, including abstentions | 0.469 / 0.489 ms | 87.394 / 96.932 ms |
| 38 pairs both engines decided in agreement with the labels | 0.286 / 0.432 ms | 11.033 / 15.017 ms |

The second row selects cases after observing agreement. Both engines parse both original strings on every call. The Python runner disables VeriMath's reference cache and declares a variable when a pair has a single candidate letter. KAS receives its upstream function declarations and form-insensitive settings. The run used Windows 11 x64 build 26200, an AMD Ryzen 7 7840HS, a Rust 1.100.1 release wheel, CPython 3.12.16 and Node 24.22.3. Each row has one warm-up and 51 timed in-process passes. The median and p95 are the 26th and 49th ordered values. Timing includes the language API calls and excludes installation, process startup, fixture reading and summary generation. [Python driver](kas_comparisons.py) · [Node driver](kas_baseline.mjs)

### Original model answers

Across 33,770 unedited generation-zero answers on OpenR1 shards 0, 1 and 19, RC38 recovered 11 matches, three of them on shard 19. A separate reader split the final boxed product into two factors and multiplied their rational coefficient vectors. All 11 matched their keys. For each, the expanded key also earned credit, and adding one to the expanded key was rejected. Both controls used the original response. Another 50 undecided rows changed diagnostics and 33,709 complete verdict records were byte-identical. This measures final-expression equality. [Per-row factors, coefficient vectors and input hashes](factored-openr1-results.json)

### Reproduce the comparisons

Download the [pinned KAS source file](https://raw.githubusercontent.com/Khan/perseus/8dab55af07eb90ef1a0696b5dd54efafbd17dc7a/packages/kas/src/__tests__/comparing.test.ts) as `comparing.test.ts`. Run the first command in an empty directory and pass its path as `KAS_DIR`. Run the other commands from the VeriMath checkout with Python 3.12, Node 24 and the source wheel installed. Omit `--upstream KAS_DIR` to measure only VeriMath. For the OpenR1 replay, prepare the [pinned JSONL inputs](parallel-jsonl.md) and point `--baseline-python` at an environment with the [RC37 source build](https://github.com/hsreika/VeriMath/tree/0c61787a1470f6b48011e19fc9fe7e8fcfa3b6fc).

~~~sh
npm install --ignore-scripts --save-exact @khanacademy/kas@3.1.1 underscore@1.13.7
python benchmarks/kas_comparisons.py comparing.test.ts --upstream KAS_DIR --output local-kas.json
python benchmarks/factored_replay.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC37_PYTHON --candidate-python PATH_TO_RC38_PYTHON --output local-openr1.json
~~~

## Cost of sparse polynomial products

RC55 grades `x^32-1` against `(x^16-1)*(x^16+1)` in 18.28 µs on this Windows machine, down from 225.25 µs with public RC54. The Rust multiplier skips rational arithmetic when either coefficient is zero. When the output coefficient is zero, it can also store the checked product directly. The verifier continues to charge two work units per coefficient pair. [Recorded CLI, tests and benchmark](https://raw.githubusercontent.com/hsreika/VeriMath/af7957141e70c56f194adc786136c43fec1b9bf8/examples/sparse-products.mp4) · [Measured samples and binary hashes](sparse-products-results.json)

| Input | RC54 median / p95, µs | RC55 median / p95, µs |
| --- | ---: | ---: |
| `1/2` and `0.5` | 2.30 / 2.85 | 2.26 / 2.72 |
| `x^2-9` and `(x-3)*(x+3)` | 6.87 / 7.41 | 5.68 / 6.58 |
| `x^32-1` and `(x^16-1)*(x^16+1)` | 225.25 / 234.45 | 18.28 / 19.77 |
| `x^128` and `x^64*x^64` | 2,762.28 / 2,879.41 | 43.80 / 48.67 |
| `(x+1)^32` and `(1+x)^32` | 616.08 / 721.85 | 583.10 / 619.38 |
| Khan Academy comparison suite, **per 144 pairs** | 500.35 / 589.40 | 420.35 / 496.70 |

Both wheels returned the same verdict and diagnostic on all 144 KAS pairs. Each produced 30 matches, nine differences and 105 unsupported expressions. One of the nine differences is the exact-versus-approximate comparison on line 225 described above. On the five individual identities, both builds rejected a one-term error and reached a decision at the same minimum work budget. A separate regression test uses rational coefficients with missing powers, including middle terms that cancel. [Correctness tests](../tests/test_factored_polynomials.py)

We also graded all 68,505 OpenR1 model responses from shards 0, 1 and 19 using each installed Python CLI. Every output record matched byte for byte, including ungraded rows and source offsets. To repeat the check, export each pinned shard using `python -m verimath.openr1 SHARD --all-generations -o all.jsonl`, run `python -m verimath batch all.jsonl` with each build and compare their UTF-8 output files with the recorded verdict hashes. [Shard hashes and expected verdict hashes](openr1-generations-results.json)

Timings include both parses through the uncached Python API on a Ryzen 7 7840HS, Windows 11 x64 build 26200 and CPython 3.12.16. The candidate used `maturin build --release --locked` and rustc 1.100.1. The five individual fixtures allow degree 128. The KAS suite uses the default degree limit of 32. Each build ran in four fresh processes in alternating pairs, with one warm-up and seven measured sweeps per workload per process. The table gives the median and nearest-rank p95 of the 28 sweep averages. Install the public RC54 wheel and the source build into separate environments and use the pinned KAS file above. [Benchmark driver](sparse_products.py)

~~~sh
python benchmarks/sparse_products.py comparing.test.ts --baseline-python PATH_TO_RC54_PYTHON --candidate-python PATH_TO_RC55_PYTHON --output local-sparse-products.json
~~~
