# Grade GSM8K in EleutherAI’s evaluation harness

The `verimath_gsm8k` task keeps the standard five-example GSM8K prompt and sends the full model response to VeriMath. The report gives three fractions over **all questions**. A match earns credit, a mismatch means the submitted number differs, and an ungraded answer needs review. Missing final answers, conflicting declarations and malformed numbers can all lead to review. Invalid reference answers and execution failures stop the run.

## Run the task

Use Python 3.12 or 3.13. From a checkout of VeriMath, install the public wheel and the harness in the same environment. These two task files can also be copied into an existing evaluation project. Pass their directory to `--include_path`. [Task definition](../examples/lm_eval_gsm8k/verimath_gsm8k.yaml) · [Scoring function](../examples/lm_eval_gsm8k/score.py)

~~~sh
python -m pip install verimath
python -m pip install lm-eval==0.4.13
lm-eval run --model dummy --tasks verimath_gsm8k --include_path examples/lm_eval_gsm8k --limit 3
~~~

When redirecting the Windows CLI output to a file, set PowerShell’s `$env:PYTHONUTF8="1"` so the table’s arrow symbols are written in UTF-8. The first run downloads the pinned public GSM8K dataset. The harness’s dummy model returns `lol` for every question, so the installation check should show `answer_ungraded` equal to 1. For a model evaluation, supply your usual model backend and arguments, remove `--limit 3`, and add `--log_samples --output_path results` to retain each response and its score. The task expects one generation per question. [Harness model guide](https://github.com/EleutherAI/lm-evaluation-harness/blob/ddd67220430a2470529f25fd5c05a576ca1057a0/docs/model_guide.md)

## Replay results

We ran the task and both stock GSM8K filters on 5,276 original model responses to 1,319 questions. The archive supplies a correctness label for every response. It marks all 15 responses with missing or malformed answers as incorrect. Rates and counts use the full archive. [Original responses and answer keys](https://github.com/openai/grade-school-math/tree/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data) · [Stock GSM8K configuration](https://github.com/EleutherAI/lm-evaluation-harness/blob/ddd67220430a2470529f25fd5c05a576ca1057a0/lm_eval/tasks/gsm8k/gsm8k.yaml)

| Scoring rule | Received credit | Scored incorrect | Left ungraded | Archive-correct responses denied credit |
| --- | ---: | ---: | ---: | ---: |
| VeriMath | 2,001 | 3,260 | 15 | 0 |
| Stock flexible extraction | 2,001 | 3,275 | 0 | 0 |
| Stock strict match | 0 | 5,276 | 0 | 2,001 |
| Stock strict match after converting the marker | 2,001 | 3,275 | 0 | 0 |

The archive writes final answers with `A:`. The stock strict filter expects `####`. Changing only the line-leading `A: ` to `#### ` let strict match recover every archive-correct response. No rule credited an archive-incorrect response in either run. The distinction matters for review. On a separate control with reference 5 and response “I considered 5.”, flexible extraction gave credit and VeriMath flagged the missing submission. [Counts, controls, per-model breakdown and elapsed replay times](https://raw.githubusercontent.com/hsreika/VeriMath/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/lm-eval-gsm8k-results.json)

To check the nine controls offline, run the first command below. For the full replay, download the two files listed in the GSM8K benchmark to a directory named `gsm8k-data`. The second command checks their hashes and runs the installed harness. It replays stored text with zero demonstrations and times request construction, replay, scoring and sample logging. Model inference time is excluded. The stock task runs two filters in one pass. [GSM8K data files](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/gsm8k.md) · [Recorded terminal session](https://raw.githubusercontent.com/hsreika/VeriMath/43603f8f095f6f89624083c78cb4a98267036953/examples/lm-eval-gsm8k.cast)

~~~sh
python benchmarks/lm_eval_gsm8k.py
python benchmarks/lm_eval_gsm8k.py gsm8k-data --output results.json
~~~
