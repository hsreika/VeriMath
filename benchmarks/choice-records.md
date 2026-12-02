# Reading final choices on AQuA and OpenR1

RC41 gave B full credit for a response containing `Answer A` followed by `Final answer: B`. RC42 recognizes both declarations and returns `inconclusive`. A single line such as `Answer: Option B` now grades as B. [Choice grammar](../docs/semantics.md#single-choice-answers) · [Recorded examples and benchmark](../examples/choice-records.cast)

## Coverage and controls

We graded all three raw AQuA-RAT splits. Each submission was the dataset author's full rationale and each key was the supplied option letter. The test split informed the grammar. The separate validation and training splits were run after implementation. [Dataset card and license](https://huggingface.co/datasets/deepmind/aqua_rat) · [Pinned files](https://huggingface.co/datasets/deepmind/aqua_rat/tree/33301c6a050c96af81f63cad5562cb5363e88971/raw)

| Split | Rows | RC41 decisions | RC42 decisions | RC42 abstentions | Letters differing from the key |
| --- | ---: | ---: | ---: | ---: | ---: |
| Test | 254 | 105 | 197 | 57 | 0 |
| Validation | 254 | 107 | 192 | 62 | 0 |
| Train | 97,467 | 40,912 | 66,580 | 30,887 | 9 |

Across all 66,969 RC42 decisions, an independent reader of the final uppercase letter agreed with the verdict. For every decided rationale, we also graded against that letter, against a different legal letter and after inserting a conflicting answer record. Every matching key earned credit, every different key was rejected and every conflict went to review. These checks concern the submitted choice. Establishing whether it solves the question requires separate evidence.

RC42 gained 94 test decisions and withdrew two. Test rows 86 and 216 each declare a result in the working and then supply a final letter. RC42 abstains even when the earlier result might describe the same option. On training data it gained 25,835 decisions and withdrew 167. Bare final letters following prose and unspecified option lists still account for some omissions. [Counts and input digests](choice-records-results.json)

### What the nine training disagreements mean

Both versions found the same nine disagreements. The zero-based row indices refer to the pinned training file. Checking the questions and answer options explains why a mismatch with a key cannot by itself establish that the rationale is wrong.

| Training row | Independent check |
| --- | --- |
| 5,780 and 42,167 | Both reference keys are wrong. For the three-sided fence, the area is `2x²` and the fenced length is `4x`. Areas of 1,250 and 1,800 give lengths of 100 and 120. Both are option C, which both rationales select. |
| 22,588 and 48,453 | Choosing four of five couples and one person per couple gives `5 × 2⁴ = 80` (D). Three questions with four choices yield `4³ − 1 = 63` answer patterns with at least one mistake (C). Each rationale gives the correct numerical value and then selects a different letter. |
| 52,360 and 52,973 | Exactly 12 of 32 subsets have maximum 3 or 4, so the probability is 3/8 (B). Among 1 through 100, forty integers are congruent to 0 or 4 modulo 5, giving 2/5 (E) for divisibility of the product of two consecutive integers. Both final letters disagree with the calculation. |
| 20,946 | Three distinct people around a circle have `(3 − 1)! = 2` seating orders (A). The key is C and the rationale selects E after calculating for seven people. |
| 19,119 and 42,001 | The question and its closing condition specify different numbers of questions. Even reading the opening literally gives `3⁶ − 1 = 728` and `2⁵ − 1 = 31`, respectively. Neither value appears in its question's options. |

### Model responses

We also replayed all 33,770 original OpenR1 responses in generation zero of shards 0, 1 and 19. Four previously ungraded responses ended with a marked choice that agreed with the reference. One response declared B with an explanation and then separately boxed B. RC42 sent the repeated declaration to review. Every other output row was byte-identical. [OpenR1 source and reproduction](parallel-jsonl.md) · [Changed rows and output hashes](choice-records-results.json)

## Timing and comparison

| Warm serial sweep, 254 full rationales | Test median / p95, ms | Validation median / p95, ms |
| --- | ---: | ---: |
| VeriMath RC41 | 0.243 / 0.303 | 0.246 / 0.295 |
| VeriMath RC42 | 0.373 / 0.417 | 0.358 / 0.396 |
| Math-Verify 0.9.0, uppercase string extraction | 4.011 / 4.185 | 3.573 / 3.629 |

The extra parsing and decisions cost 0.130 ms per test split and 0.112 ms per validation split at the median. Math-Verify's A–E string extractor agreed with the independent reader on 162 test and 157 validation rows, and disagreed on 6 and 8. It decided another 6 and 11 rows where the reader could not identify a terminal letter, and abstained on 80 and 78. Its policy can select a letter mentioned earlier. [Math-Verify comparison configuration](openr1_choices.py) · [Upstream parser](https://github.com/huggingface/Math-Verify)

We used Windows 11 x64, an AMD Ryzen 7 7840HS, CPython 3.12.16, PyArrow 26.0.1 and a Rust 1.100.1 release build. Each interpreter performed a warm-up. VeriMath reused one verifier with one worker across 21 timed scalar sweeps. Math-Verify reused its parsed reference letters across five sweeps with library timeouts disabled on Windows. The timer covers extraction, grading and collecting decisions. Reading Parquet, starting Python and running controls were outside the timer. p95 is the nearest-rank estimate. The driver records all samples.

## Reproduce

Use Python 3.11+ with PyArrow, three AQuA Parquet files and the three pinned OpenR1 JSONL exports. Install the RC41 and RC42 wheels in separate environments. Run the driver with RC42. Install Math-Verify 0.9.0 and its benchmark dependencies in the third environment. [AQuA files](https://huggingface.co/datasets/deepmind/aqua_rat/tree/33301c6a050c96af81f63cad5562cb5363e88971/raw) · [OpenR1 export commands](parallel-jsonl.md) · [Dependency versions](requirements.txt)

~~~sh
python benchmarks/choice_records.py --aqua test.parquet validation.parquet train.parquet --openr1 shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python path/to/rc41/python --math-verify-python path/to/math-verify/python --output results.json
~~~

[Benchmark driver](choice_records.py) · [Recorded run](../examples/choice-records.cast)
