# RC51 release review

On 5,276 archived GSM8K model responses, the public Windows wheel accepted 2,001 final answers, rejected 3,260 and left 15 missing or malformed answers ungraded. Every decision agreed with the dataset label. A separate test of worked solutions found a false accept when a nonbreaking space hides an earlier declaration. RC52 corrects that case. [GSM8K labels and provenance](gsm8k.md) · [Conflict replay](#conflicting-final-answers)

## Short mathematical expressions

The common batch has eight rational and eight polynomial pairs, repeated eight times. All six comparison configurations below returned the 128 expected decisions in order. They used the same Python loop and a warm 32-entry reference cache. The fraction and polynomial columns show single-call medians. The batch columns include parsing the candidate, comparison and collecting Python decisions. [All timings, counts and wheel checksum](rc51-scalar-results.json) · [Terminal recording](../examples/rc51-comparison.cast)

| Engine | Fraction, µs | Polynomial, µs | Batch median, ms | Batch p95, ms |
| --- | ---: | ---: | ---: | ---: |
| VeriMath RC51 | 2.20 | 3.20 | 0.336 | 0.341 |
| SymPy 1.14.0 | 150.65 | 170.50 | 21.081 | 22.286 |
| MathHook 0.1.4 | 567.45 | 589.95 | 68.480 | 80.301 |
| Math-Verify 0.9.0 | 816.60 | 3,164.60 | 69.432 | 72.088 |
| Math-Verify main, ba3d3aa | 754.40 | 3,298.30 | 67.662 | 70.164 |
| Math-Verify PR 92, eb44afc | 728.60 | 3,076.50 | 67.983 | 75.119 |

Python's `Fraction` was faster than VeriMath for fraction literals alone, at 1.80 versus 2.20 µs. Python's `int` comparison took 0.20 µs versus 1.90 µs through VeriMath. The native four-worker VeriMath batch processed the same 128 mixed pairs in 0.116 ms median. For the ten distinct relation and absolute-value fixtures, RC51 returned all ten expected decisions. Math-Verify 0.9.0 returned three correct decisions, five false negatives, one false positive and one exception under the real-solution-set interpretation. [Fixtures, adapters and cache policy](run.py) · [Upstream main](https://github.com/huggingface/Math-Verify/commit/ba3d3aaff23b3f4cac7a14672b4f6e293d97c98b) · [Upstream comparison branch](https://github.com/huggingface/Math-Verify/commit/eb44afc815f1ed9d10a91836c2246b8c17c3da97)

## Worked GSM8K responses

The timed sample contains 480 complete responses, four model generations for every eleventh question. Each configuration graded the entire corpus, warmed the sample once, and then ran eleven timed sweeps. The controls include conflicting declarations, malformed separators and near-equal decimals. [Row counts, verdict hashes, controls and trial times](rc51-gsm8k-results.json)

| Grader | Median for 480, ms | p95, ms | Controls agreeing with the numeric protocol |
| --- | ---: | ---: | ---: |
| Published GSM8K string rule | 0.237 | 0.263 | 1/9 |
| Python exact decimal | 0.639 | 0.652 | 9/9 |
| VeriMath RC51, scalar | 0.970 | 1.452 | 9/9 |
| VeriMath RC51, four-worker batches | 0.462 | 0.582 | 9/9 |
| Math-Verify 0.9.0, complete responses | 167.882 | 171.101 | 2/9 |
| Math-Verify 0.9.0, extracted numeric fields | 123.146 | 141.545 | 8/9 |
| Math-Verify PR 92, extracted numeric fields | 122.562 | 126.514 | 8/9 |

The source string rule and Math-Verify's complete-response path matched all 5,276 binary labels, including the 15 malformed or unmarked answers labelled incorrect by the dataset. VeriMath and Python Decimal agreed on all 5,276 protocol outcomes, including those 15 abstentions. The timing for numeric-field Math-Verify includes field extraction. All graders scored the final answer only. [Dataset and scoring protocol](gsm8k.md)

## Conflicting final answers

With a key of 3, RC51 awards credit for `I checked.\u00a0The correct answer is 2.\nFinal answer: 3`, where the escapes denote a nonbreaking space and a newline. It also accepts `計算終了。**Final Answer:** 2\nFinal answer: 3`. RC52 reports `inconclusive` for both and points to the later declaration in the original UTF-8 text. The shared contract exercises both inputs through the native and WebAssembly interfaces. [Regression fixtures](../fixtures/contract.json) · [Replay and diagnostic offsets](unicode-boundaries-results.json) · [Recorded comparison](../examples/unicode-boundaries.cast)

Reading two roughly 3 KB worked answers ending in boxed fractions took 4.25 µs on RC2, 10.75 µs on RC33 and about 21.5 µs on the released RC51 wheel. RC2 also awarded credit for `Do not submit \boxed{3}.` and `2 \times \boxed{3}`. RC33 and RC51 sent both to review. These paired comparisons used eight fresh process pairs in alternating order and 201 timed repetitions per process. [RC2 comparison](rc51-vs-rc2.json) · [RC33 comparison](rc51-vs-rc33.json)

The revised scanner selects declaration prefixes by their initial letter. Using the same local compiler and release profile for both wheels, the median for the two boxed answers was 21.8 µs on the rebuilt RC51 and 19.9 µs on RC52. On a whole 11,257-response OpenR1 shard, launching the Python CLI, reading the file and collecting its output took 269.6 ms for public RC51 and 275.3 ms for RC52. All 33,770 original response records across three shards produced byte-identical output, including diagnostic offsets and witnesses. The two direct regressions are constructed examples. [Paired local builds](completion-scan-results.json) · [OpenR1 output hashes and times](unicode-boundaries-results.json)

RC51 and RC52 also produced the same ordered verdict digest on all 97,975 AQuA rationales, including the status, decision, message, side, offset and witness. The RC52 Node module agreed with both Python wheels. RC52 reproduced the GSM8K decision hash and all nine controls above. The AQuA and GSM8K replays check whether established decisions changed. [AQuA inputs and replay method](node-rubrics.md) · [GSM8K hashes](rc51-gsm8k-results.json)

## Reproduce

Measurements used Windows 11 x64, an AMD Ryzen 7 7840HS with 16 logical processors, and CPython 3.12.16. The tagged Windows job built the wheel with rustc 1.100.1 and `maturin build --release --locked`. The comparison matched the installed native extension bytes to the released wheel. Scalar comparisons ran 12 sweeps per cache configuration and nine serial batch trials in fresh engine processes. p95 uses nearest rank. Upstream timeouts were disabled on Windows. The harness enforces a subprocess deadline. The reported timings describe this host and these inputs. [Tagged build](https://github.com/hsreika/VeriMath/actions/runs/47006095723/job/143911509249) · [Full benchmark method](README.md#reproduce)

In a fresh CPython 3.12 environment, install the benchmark pins and download the platform wheel from the RC51 release. Install that file and pass the same path to the scalar benchmark. Prepare the two pinned Math-Verify source checkouts and download the two original GSM8K JSONL files using the linked instructions. [Release wheels](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.51) · [Checkout commands](README.md#reproduce) · [GSM8K files](gsm8k.md#reproduce)

~~~sh
python -m pip install -r benchmarks/requirements.txt
python -m pip install PATH_TO_WHEEL
python benchmarks/run.py --rounds 12 --wheel PATH_TO_WHEEL --math-verify-src .tools/math-verify --math-verify-src .tools/math-verify-pr92 --output scalar.json
python benchmarks/gsm8k.py GSM8K_DIRECTORY --candidate-python PATH_TO_ENV_PYTHON --math-verify-src .tools/math-verify-pr92 --output gsm8k.json
~~~

For the extraction comparison, install each build in a separate environment and run from the candidate environment. The replay checks the first-generation input hashes for OpenR1 shards 0, 1 and 19. [Preparing the OpenR1 exports](binomial-counts.md)

~~~sh
python benchmarks/scalar_control.py --baseline-python BASELINE_PYTHON --output pairs.json
python benchmarks/unicode_boundaries.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python BASELINE_PYTHON --output boundaries.json
~~~
