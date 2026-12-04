# Reviewing keys when answer options move

Two copies of an AQuA rectangle question both name **B** as the answer. In one copy B is 20 cm. In the other it is 40 cm. If the breadth is `x`, the change in area is `(2x − 5)(x + 5) − 2x² = 5x − 25 = 75`. The breadth is 20 cm and the requested length is **40 cm**. A verifier comparing letters can therefore reward a wrong answer even when it reads the letter correctly.

## Run the review

With uv and local Parquet files, run the example from any directory. The script requests Python 3.11+, pins Polars 2.2.0 and pins VeriMath 0.1.1 from PyPI for reproducibility. [Example script](../examples/review_choice_keys.py) · [AQuA input files](https://huggingface.co/datasets/deepmind/aqua_rat/tree/33301c6a050c96af81f63cad5562cb5363e88971/raw)

~~~sh
uv run https://raw.githubusercontent.com/hsreika/VeriMath/main/examples/review_choice_keys.py train.parquet validation.parquet test.parquet > findings.jsonl
~~~

From a checkout, replace the URL with `examples/review_choice_keys.py`. To use an existing Python environment, install the public wheel and `polars==2.2.0`, then run the local script with `python`. [Public installation](../README.md#get-your-first-verdict) · [How uv runs a script](https://docs.astral.sh/uv/guides/scripts/)

Use string columns named `question` and `correct`, with `options` a list of labelled strings such as `["A)20 cm", "B)40 cm"]`. A label is a unique uppercase ASCII letter followed by `)`, `.` or `:`. A question can have 2–26 labels. The optional `rationale` column holds the original response. The review groups identical question text and identical collections of option texts, including multiplicity. It strips option labels and surrounding whitespace before comparing the text selected by each key.

Each JSON line identifies one group whose keys select different text. Its rows include the source file, zero-based row number, key, selected text and the installed verifier's verdict on the rationale against that row's local key. A missing rationale gives a null status. Counts go to standard error. The command exits with 0 for a completed scan with no findings, 1 for conflicting groups and 2 for invalid inputs. Use the source row to read the question and all options before choosing any correction.

Equivalent wording or numbers can still produce different text. Conversely, positional options such as “both A and C” may change meaning when reordered even when their text is identical. This review measures literal consistency. [How Polars reads Parquet projections](https://docs.pola.rs/api/python/stable/reference/api/polars.scan_parquet.html)

## Full AQuA scan

The three pinned files contain 97,975 rows. We found 222 repeated question-and-option groups covering 474 rows. Nine groups, all in the training split, selected different texts across their copies. They contained 20 rows. No group under this exact matching rule spanned two splits. [Dataset card and license](https://huggingface.co/datasets/deepmind/aqua_rat) · [Stable scan, source hashes and row-by-row review](choice-key-review-v011.json)

| Method | Groups flagged | Groups with different selected text | Such groups missed |
| --- | ---: | ---: | ---: |
| Require the literal labelled option list in its original order, then compare keys | 0 | 0 | 9 |
| Match the same question and option texts in any order, then compare letters | 90 | 6 | 3 |
| Match the same question and option texts in any order, then resolve and compare the keys' texts | 9 | 9 | 0 |

An independent Python index read all files with PyArrow and reproduced every flagged row and selected value. These nine groups also expose a different issue from disagreement between the final letter of a rationale and its individual key. For example, the original muffin response in row 64,232 declares D and its key is D. Both select six guests, although the question gives four. [Earlier final-letter study](choice-records.md#what-the-nine-training-disagreements-mean)

## Mathematical review

| Training rows, zero-based | Calculation and reviewed answer |
| --- | --- |
| 7,567 / 51,785 | Rectangle length **40 cm** from the area equation above. |
| 15,995 / 28,240 | Joining the three triangular prisms along full rectangular faces with aligned ends gives a trapezoidal cross-section. Its four edges give four side faces. The two ends make **6**. The driver counts the corners on an exact triangular lattice. |
| 25,388 / 80,106 | Relative speed is 36 km/h or 10 m/s. Overtaking the bike in 40 seconds gives **400 meters**, treating its length as negligible. |
| 26,663 / 47,092 | The product starting at positive integer `k` equals `n! × binomial(k+n−1, n)`, so **n!** always divides it. At `n=2, k=1` every other listed expression fails. |
| 30,250 / 78,191 | The common positive factors of 56 and 96 are 1, 2, 4 and 8. The count is **4**. |
| 33,352 / 67,702 | Two groups with mean ages of 16 and 15 can have different relative sizes. The overall mean **cannot be computed** from the supplied information. |
| 36,399 / 40,063 / 65,343 / 65,466 | Both numbers solve `(x−3)²=36`. Since they differ, they are 9 and −3, with sum **6**. |
| 64,232 / 93,328 | If `g` guests were invited, `5g+2 = 6(g−1)+4`. There were **4** invited guests. |
| 5,497 / 61,579 | Counting only two-digit multiples of 9 with digit sum 9 gives **9**. Including the single-digit number 9 gives **10**. The two rationales use different conventions. We left both rows out of the corrected-key controls. |

We resolved 18 rows in eight groups. Eight source keys selected the wrong option under the stated readings. We used a separate set of reviewed keys to test grading and preserved the original files.

| Stable v0.1.1 decisions | Under source keys | Under reviewed keys |
| --- | ---: | ---: |
| Wrong selections given credit, across all 90 legal single-letter controls | 8 | 0 |
| Correct selections denied credit, across those controls | 8 | 0 |
| Wrong original rationales given credit, among 17 with an independently readable final letter | 3 | 0 |
| Correct original rationales given credit | 5 | 5 |
| Original rationales sent to review | 9 | 9 |

With the reviewed keys, v0.1.1 correctly rejected all three previously rewarded original responses. One more rationale ended in a distance without a final letter and was excluded from the 17. These are targeted cases selected because the keys disagreed. They do not estimate the frequency of wrong keys in AQuA. [Label-check command](../docs/cli.md#check-a-grader-against-reviewed-answers)

## Timing and reproduction

The three-file review took **175.64 ms median** and **223.03 ms p95** in an initialized Python process. Each call reopened the original files, validated their keys, formed the repeated groups, graded the flagged rationales and returned the findings in memory. Python startup, imports, JSON serialization, the independent index and the mathematical checks were outside the timer. We used one warm-up and eleven measured runs with a warm filesystem cache. p95 is the largest of those eleven samples. The host was Windows 11 x64 on an AMD Ryzen 7 7840HS with CPython 3.12.16, Polars 2.2.0, PyArrow 26.0.1 and the public v0.1.1 wheel.

To reproduce the study, install PyArrow 26.0.1 in the review environment. Use the same v0.1.1 Python environment for the `check-labels` replay. Use the files from the pinned raw split in train, validation, test order. The driver checks all three input hashes before grading.

~~~sh
python benchmarks/choice_key_review.py train.parquet validation.parquet test.parquet --check-labels-python path/to/stable/python --output results.json
~~~

[Benchmark driver](choice_key_review.py) · [Stable measurements](choice-key-review-v011.json) · [v0.1.0 scan](choice-key-review-v010.json) · [Original RC33 scan and RC42 controls](choice-key-review-results.json) · [Recorded run](../examples/choice-key-review.cast)
