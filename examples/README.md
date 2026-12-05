# Runnable workflows

Start with the [interactive checker](https://hsreika.github.io/VeriMath/checker.html) or install the Python package and open the [quick-start notebook](https://github.com/hsreika/VeriMath/blob/main/examples/quickstart.ipynb).

| Workflow | Example | What to inspect |
| --- | --- | --- |
| Audit a batch | `python -m verimath batch --completion --review examples/answers.jsonl` | Per-row verdict, diagnostic and input identifier. [Dataset](answers.jsonl) |
| Check a grading rubric | `python -m verimath check-labels examples/grading-rubrics.jsonl` | The expected equivalent, different and review outcomes. [Labelled input](grading-rubrics.jsonl) |
| Use an RL reward | `python -m examples.trl_reward` | A correct answer, a wrong answer and a withheld reward. [TRL adapter](trl_reward.py) · [Recorded CPU optimizer step](trl-generated.cast) |
| Supply question-specific rules | [veRL reward function](verl_reward.py) | Configure the ungraded score and pass typed answer keys. [Integration guide](../docs/verl.md) |
| Grade from JavaScript | [GSM8K Node example](node-gsm8k.mjs) | Run the example against an installed npm package as described in the [JavaScript guide](../docs/node.md). |

The mathematical JSONL files are labelled inputs shared by CI and the benchmark suite. They also work as small editable CLI examples. Historical recordings are available with the exact code and measurements from their original studies. [Benchmark suites](../benchmarks/README.md) · [Historical archive](../docs/research-history.md)
