# Grading one solution against several answer keys

On the two original responses to an OpenR1 geometry question, grading against both valid surface areas took 10.97 µs per response in RC47 and 16.17 µs in RC46. Both awarded credit for 22 and 94. The solutions are 18,571 and 28,985 UTF-8 bytes long. RC47 parses each submitted solution once, then compares its value with the prepared keys in order. [Question and derivation](metric-area.md#a-single-key-misses-a-possible-area) · [Raw timings and response hashes](shared-candidate-results.json)

| Keys per question | RC46 µs/response | RC47 µs/response |
| ---: | ---: | ---: |
| 1 | 9.62 | 9.18 |
| 2 | 16.17 | 10.97 |
| 8 | 70.90 | 13.30 |
| 32 | 291.68 | 23.45 |
| 64 | 640.64 | 88.86 |

The one-key run uses the stored answer 22. The two-key run uses the reviewed answers 22 and 94. The larger lists put deliberately wrong integers before those two keys to measure the cost of a late match. Each timed call graded 64 responses, alternating the two original submissions 32 times. The 64-key list exceeds the verifier's default 32-entry reference cache.

## Checks on other datasets

On 5,573 short DROP submissions with numerical annotations, both builds agreed with exact fraction membership on every row and accepted 5,022. Median time for the full batch was 19.43 ms in RC46 and 18.86 ms in RC47. [DROP selection and annotation review](accepted-answers.md#agreement-with-held-out-numerical-annotations)

For each of the 5,276 archived GSM8K solutions we prepended a fixed incorrect key to the original reference. Both wheels returned the same reference index, decision, status, message, operand, byte offset and witness on every row. Each decision also matched the independent decimal check. There were 2,001 matches, 3,260 differences and 15 abstentions. [Dataset and independent comparison](gsm8k.md) · [Replay digest](shared-candidate-results.json)

## Reusing a question's keys in RC48

An application can validate a question once with `Verifier.prepare_any` and reuse the resulting answer list. On 5,573 DROP rows, the public API returned the exact reference position predicted by independently comparing fractions. Of 5,022 matches, 4,778 matched the first key and 244 matched a later key. The other 551 differed from every key. On GSM8K, the application reused a prepared pair of keys for each question's four submissions. All 5,276 reference positions and diagnostics matched RC47. [Python example](../docs/python.md#reusing-several-accepted-answers) · [Counts and timing samples](prepared-answers-results.json)

The TRL callback now reuses a prepared list for consecutive responses with the same keys and grading rule within a batch. The table compares installed RC47 and RC48 wheels on the OpenR1 workload above. The larger lists place deliberately wrong keys before the two valid areas. Each recorded median covers eight timed batches of 64 responses.

| Number of keys | RC47 µs/response | RC48 µs/response |
| ---: | ---: | ---: |
| 1 | 9.37 | 9.27 |
| 2 | 11.40 | 10.89 |
| 8 | 14.54 | 12.25 |
| 32 | 26.19 | 18.23 |
| 64 | 93.65 | 26.65 |

The short DROP workload used a different annotation list for each question. Its median batch time rose from 19.35 to 20.06 ms. The two-key OpenR1 result and the short DROP timings are specific to this machine and run. To replay RC48, use the command below with RC47 as the baseline, RC48 as the active environment and the additional flag `--prepared-replay`. [Terminal recording](../examples/prepared-answers.cast)

## Reproduce

Install RC46 and RC47 in separate Python environments. Install PyArrow in the RC47 environment. The command uses the DROP development file, OpenR1 all/train shard 0 and the directory containing both GSM8K files. The driver checks the source file hashes before measuring. [DROP and OpenR1 inputs](accepted-answers.md#reproduce) · [GSM8K inputs](gsm8k.md)

~~~sh
python benchmarks/shared_candidate.py drop_dataset_dev.json shard-0.parquet gsm8k --baseline-python /path/to/rc46/python --output results.json
~~~

The recording used Windows 11, a Ryzen 7 7840HS, CPython 3.12.16 and one native worker. Each wheel ran in two fresh processes, in RC46 / RC47 / RC47 / RC46 order. Each process warmed every workload once and then measured it four times, alternating workload order. The table reports medians across the eight measured batches per wheel. Timing includes the TRL callback, key preparation, grading and reward-list construction. Dataset loading and independent checks took place outside the timed interval. [Benchmark driver](shared_candidate.py) · [Terminal recording](../examples/shared-candidate.cast)

## Grading JSON Lines files

The RC49 CLI graded 5,573 DROP rows with their earlier numerical annotations as accepted keys. Every verdict and selected key agreed with an independent exact fraction check. RC48 and RC49 emitted byte-identical output and summaries on the single-key version of the file. RC49 also produced byte-identical results with one and four workers on the array version.

| Installed command | Median ms per 5,573 rows |
| --- | ---: |
| RC48, primary key | 83.06 |
| RC49, primary key | 83.90 |
| RC49, earlier annotations, one worker | 85.78 |
| RC49, earlier annotations, four workers | 80.92 |

On four previously reviewed DROP questions, `check-labels` identified the key responsible for each of four incorrect rewards. Using the passage-derived keys gave four correct accepts and four correct rejects. On a separate 5,276-row GSM8K replay, the four-worker CLI matched the RC48 Python API on the index and all diagnostic fields using the fixed incorrect key and original reference described above. [Passage review](accepted-answers.md#four-checks-against-the-passages) · [Raw results](cli-alternatives-results.json) · [Recording](../examples/cli-alternatives.cast)

To repeat the CLI timings, run the following from RC49 with an RC48 Python environment for the baseline. Timing includes a fresh Python process, importing the installed wheel, reading the input file, and capturing both output streams. Each configuration ran once before eight measured passes. The four configurations rotated through all four positions on Windows 11 with a Ryzen 7 7840HS and CPython 3.12.16. [Driver](cli_alternatives.py)

~~~sh
python benchmarks/cli_alternatives.py drop_dataset_dev.json gsm8k --baseline-python /path/to/rc48/python --output results.json
~~~
