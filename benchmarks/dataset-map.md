# Grading a disk-backed Hugging Face Dataset

## Per-question rules

We compared two calls on the same 169 reviewed OpenR1 responses. The first used completion grading for every row. The second also read each question’s answer type, unit, tolerance or choice alphabet from trusted columns. It matched the command-line grader on every field of all 169 verdicts. Of 143 responses previously sent to review, 106 earned credit, two were rejected and 35 still needed review. One previously rejected approximation earned credit under the question's declared tolerance. All 134 decisions agreed with the independent labels. This selected sample covers 13 rubrics. [Row selection and independent calculations](mixed-rewards.md#field-evaluation)

The 23 published grading examples also matched the CLI on both engines. One submission of `2` against a key of `2` moved from credit to review because its question required a unit. [Python example](../docs/huggingface-datasets.md#grade-a-split-with-per-question-rules) · [Terminal recording](../examples/dataset-rubrics.cast) · [Video](https://raw.githubusercontent.com/hsreika/VeriMath/af7957141e70c56f194adc786136c43fec1b9bf8/examples/dataset-rubrics.mp4)

| Median time for 169 disk-backed rows | RC58 with standalone adapter | RC59 installed adapter |
| --- | ---: | ---: |
| Grade and write a fresh result | 31.50 ms | 31.14 ms |
| Reopen the cached result | 6.19 ms | 6.42 ms |

Each run used one warm-up and eleven fresh/cache pairs on Windows 11, CPython 3.12.16, Datasets 5.2.0 and PyArrow 26.0.1. One native worker graded batches of 128. Timings cover the map call including disk access. Loading the input and comparing the full output with the CLI happened outside the timer. Cached trials verified both the filename and modification time. [RC58 results and hashes](dataset-rubrics-rc58-results.json) · [RC59 results and hashes](dataset-rubrics-results.json)

Run the small fixture with `python benchmarks/dataset_rubrics.py`. For the field replay, install SymPy 1.14.0 for the independent labels and supply the two pinned train shards. Add `--standalone` when using public RC58 from the checkout. [Shard downloads](mixed-rewards.md#field-evaluation) · [Benchmark driver](dataset_rubrics.py)

~~~sh
python benchmarks/dataset_rubrics.py --shards shard0.parquet shard1.parquet --output results.json
~~~

## Single grading rule

The RC41 adapter graded 5,276 archived GSM8K model responses in a median of 62.25 ms with one worker. Mapping the same VeriMath grader one row at a time took 179.81 ms. All four paths preserved every row ID, verdict and diagnostic. [Integration guide](../docs/huggingface-datasets.md) · [Raw measurements](dataset-map-results.json) · [Recorded run](../examples/hf-datasets.cast)

| Method | Median per split, ms | p95 per split, ms |
| --- | ---: | ---: |
| Row-by-row map with a reusable verifier | 179.81 | 225.13 |
| Batched map, one native worker | 62.25 | 71.65 |
| Batched map, four native workers | 68.72 | 79.29 |
| Reopen the one-worker result from disk cache | 4.69 | 9.64 |

On an AMD Ryzen 7 7840HS under Windows 11, one worker finished the fresh map 2.89× faster than the row-by-row baseline. Four workers added overhead on these short answers. Both fresh paths used the same six-field Arrow schema. The cached output occupied 3,524,472 bytes. A cache hit measures the cost to reopen that file.

We used CPython 3.12.16, Datasets 5.2.0, PyArrow 26.0.1 and a Rust 1.100.1 release build. After one warm-up per configuration, we rotated method order through eleven timed trials. p95 is the nearest-rank estimate, the largest of the eleven samples. Timings include the Python/native calls, Datasets fingerprinting, writing fresh results and opening the returned dataset. Input construction, Python startup and reading the output to check its contents ran outside the timer. Each fresh batched run used a distinct cache revision. The scalar baseline explicitly requested fresh computation.

## What the grader decided

An independent Python decimal comparison found 2,001 matches and 3,260 differences on GSM8K. Eleven responses had no unambiguous marked answer and four could not be parsed. Each method reproduced all 5,276 decisions or abstentions, and its diagnostics matched the recorded scalar output. [Dataset provenance and grading policy](gsm8k.md) · [Scalar reference results](stream-results.json)

We also graded the 254 original annotated rationales in the AQuA-RAT raw test split and reloaded the saved dataset. The grader matched 105 final choices. A separate terminal-letter reader agreed with all 105. Rotating each answer key to the next letter turned every match into a difference. The remaining 149 retained exactly the same diagnostic under both sets of keys. These were 147 unsupported expressions and two parse failures. Endings such as a bare option letter or “The correct option is C” can still go ungraded. This check measures final-choice extraction from the dataset authors' rationales. [Dataset and license](https://huggingface.co/datasets/deepmind/aqua_rat) · [Pinned test split](https://huggingface.co/datasets/deepmind/aqua_rat/resolve/33301c6a050c96af81f63cad5562cb5363e88971/raw/test-00000-of-00001.parquet)

## Which result gets reused

Three fresh Python processes graded `x^2-1` against `(x-1)(x+1)` from the same saved dataset with the same adapter file. RC33 reported `unsupported_expression`. RC41 wrote a different file with `equivalent`. The third process ran RC41 again and reused that file with its modification time intact.

Two independent jobs also tried to grade 20,000 rows into the same empty cache. On Windows a reader previously saw an incomplete Arrow schema. Both jobs now read all 20,000 grades from the same file while holding it open. A separate check writes successful grades followed by a parse failure, which exercises nullable Arrow fields when the first batch has no diagnostics to store. [Regression tests](https://github.com/hsreika/VeriMath/blob/main/tests/test_hf_datasets.py)

## Reproduce

For the alternative-key replay, see [Several accepted answers](#several-accepted-answers).

Install the checkout with `python -m pip install ".[datasets]"`. Install public RC33 and `datasets==5.2.0` into another environment. Place the two pinned GSM8K JSONL files in one directory and download the pinned AQuA test split. The driver verifies all three input hashes. [GSM8K input downloads](gsm8k.md#reproduce) · [AQuA input](https://huggingface.co/datasets/deepmind/aqua_rat/resolve/33301c6a050c96af81f63cad5562cb5363e88971/raw/test-00000-of-00001.parquet) · [Public wheel installation](../README.md#get-your-first-verdict)

~~~sh
python benchmarks/dataset_map.py path/to/gsm8k path/to/aqua-test.parquet --public-python path/to/rc33/python --output local-results.json
~~~

The JSON includes every timing sample, both sets of AQuA counts, the GSM8K diagnostic digest and the files opened in the version comparison. [Benchmark driver](dataset_map.py)

## Several accepted answers

The RC51 adapter and the same standalone file on public RC33 graded both original OpenR1 responses to a box-dimensions problem. One response ends in 22 and one in 94. Both areas satisfy the positive-integer constraints. With `["22","94"]` as the reviewed keys, the Arrow verdicts identify references 1 and 2 respectively. [Calculation and source data](accepted-answers.md) · [Recording](../examples/dataset-alternatives.cast)

On 5,573 DROP development rows with numeric annotations, we held out the last annotation as the submission and compared it to the primary key or to all earlier annotations. The first key matched on 4,778 rows. A later key matched on 244 more, and 551 had no match. An independent exact-fraction comparison checked every selected index. Both wheels also produced identical full-verdict hashes, including diagnostics. Four previously reviewed DROP questions contain conflicting annotations, so agreement here measures annotation membership. [Passage review and dataset provenance](accepted-answers.md) · [Results and hashes](dataset-alternatives-results.json)

| Median for 5,573 disk-backed rows | Public RC33 with adapter file | RC51 installed adapter |
| --- | ---: | ---: |
| Grade using the primary key | 67.26 ms | 63.83 ms |
| Grade using all earlier annotations | 76.98 ms | 68.96 ms |
| Reopen previously graded alternatives | 5.78 ms | 5.91 ms |

These measurements used CPython 3.12.16, Datasets 5.2.0 and PyArrow 26.0.1 on a Windows 11 Ryzen 7 7840HS. Both wheels were release-mode builds. Each method had one warm-up and eleven measured trials, rotating method order within each engine. Runs used one process and one native worker. Timings include fingerprinting, writing fresh Arrow results or opening the cache. Reading the rows, checking them and preparing the source data happened outside the timer. Cached runs checked the file path and modification time. [Measured trials](dataset-alternatives-results.json)

Install the RC51 checkout with `.[datasets]` in one environment and public RC33 with `datasets==5.2.0` in another. Run from the checkout with the pinned DROP development JSON and OpenR1 shard 0. The driver verifies the original input file hashes. [Inputs](accepted-answers.md#reproduce) · [Driver](dataset_alternatives.py)

~~~sh
python benchmarks/dataset_alternatives.py drop_dataset_dev.json shard-0.parquet --public-python PATH_TO_RC33_PYTHON --output dataset-alternatives-results.json
~~~
