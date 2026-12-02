# Training with several acceptable answers

The OpenR1 box question admits two surface areas under its written equations. Its stored key contains only 22 cm². We graded both original model responses using that key and then using the reviewed pair. The rewards changed from `[1, 0]` to `[1, 1]`. Both original submissions were bare numbers in the unit requested by the question. [Question, equations and dimensions](metric-area.md#a-single-key-misses-a-possible-area) · [Source row and response hashes](accepted-answers-results.json)

## What reaches the optimizer

Two CPU GRPO training runs used the same model initialization and four controlled completions. In this experiment the question required an explicit unit. The trainer took a real optimizer step in each run. The example checks each advantage entering the loss, finite model weights, and a change in those weights.

| Submitted answer | Advantage with key 22 | Advantage with keys 22 and 94 |
| --- | ---: | ---: |
| 22 cm² | +2/3 | +1/3 |
| 0.0094 m², equal to 94 cm² | −1/3 | +1/3 |
| 95 cm² | −1/3 | −2/3 |
| 94 without a unit | 0 | 0 |

TRL centered each decided reward on its group's mean with reward scaling disabled. The missing unit produced a skipped reward and zero advantage. The four prescribed completions make the sign changes reproducible. The archived responses were checked separately. [CPU training example](../examples/trl_cpu_smoke.py) · [Terminal recording](../examples/accepted-answers.cast)

## Agreement with held-out numerical annotations

We scanned all 9,536 questions in the DROP development file. We retained the 5,573 that had at least two annotations and a signed or unsigned decimal in every annotation's number field. The last annotation in source order served as the submission. Each grader received either the primary annotation or all earlier annotations for that question. An independent comparison using exact fractions checked each reward.

| Rule | Held-out matches | Median ms per 5,573 |
| --- | ---: | ---: |
| RC45 with the primary key | 4,778 | 10.46 |
| RC46 with the primary key | 4,778 | 10.26 |
| RC46 with all earlier numerical annotations | 5,022 | 19.54 |

The 244 extra agreements measure agreement among annotators. Across the selection, 1,452 questions had conflicting numbers. A source-specific review is needed before using these lists as training targets. [Raw timings, score hashes and annotation counts](accepted-answers-results.json)

## Four checks against the passages

We selected four questions with counts or differences that can be verified directly. For each we submitted every distinct annotated number to the full annotation list and to an independently checked key. Each full list accepted one incorrect number. These four examples illustrate a failure mode and do not estimate its frequency.

| Passage and question ID prefix | Calculation from the passage | Incorrect number accepted by the full list |
| --- | --- | ---: |
| NFL 1184 · `ac6ba235` | Brown scored from 53, 24 and 40 yards, for three field goals. | 2 |
| NFL 1184 · `121a8f57` | Brown's first two kicks differed by 53 − 24 = 29 yards. | 20 |
| History 1720 · `31569900` | 5,389 noncommissioned officers minus 3,183 officers gives 2,206. The primary key says 2,210. | 2,210 |
| History 1720 · `bb086dd9` | 5,389 noncommissioned officers minus 520 specialists gives 4,869. | 9,117 |

The DROP dataset was created by Dheeru Dua and colleagues. Its downloaded archive identifies the dataset license as CC BY-SA 4.0. The results file records question IDs and numerical outcomes. [Dataset archive](https://ai2-public-datasets.s3.us-west-2.amazonaws.com/drop/drop_dataset.zip) · [DROP paper](https://aclanthology.org/N19-1246/)

## Reproduce

Extract `drop_dataset_dev.json` from the linked archive and download the pinned OpenR1 all/train shard 0. The driver verifies both SHA-256 hashes. Use an RC45 Python environment for the baseline and the installed RC46 wheel with PyArrow for the candidate.

~~~sh
python benchmarks/accepted_answers.py drop_dataset_dev.json shard-0.parquet --baseline-python /path/to/rc45/python --output results.json
python examples/trl_cpu_smoke.py --box-key single
python examples/trl_cpu_smoke.py --box-key alternatives
~~~

Timing used Windows 11 on a Ryzen 7 7840HS, CPython 3.12.16 and one native worker. Each configuration warmed up on the full selection before 11 measured passes. The two RC46 configurations alternated order. Each interval includes the reward callback, reference handling, grading and list construction. Dataset loading and independent checks occur outside the interval. Local training used TRL 1.19.0, Transformers 5.25.0 and PyTorch 2.15.0. [Benchmark driver](accepted_answers.py) · [TRL reward API](https://huggingface.co/docs/trl/grpo_trainer)
