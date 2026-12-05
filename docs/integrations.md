# Integrate VeriMath

| Workflow | Start here | Integration decision |
| --- | --- | --- |
| Batch model output | [Hugging Face Datasets](huggingface-datasets.md) · [OpenR1](openr1.md) | Preserve question and generation identifiers, answer types and abstentions. |
| Training rewards | [TRL and GRPO](python.md#using-trl) · [veRL](verl.md) | Configure the numerical reward for each verdict independently. |
| Evaluation harnesses | [lm-eval](lm-eval.md) · [Inspect AI](inspect.md) | Keep the original task rubric and report coverage with accuracy. |
| Dataset review | [Polars and Parquet](../benchmarks/choice-key-review.md) | Compare resolved option text before flagging inconsistent labels. |
| Existing Math-Verify code | [Migration adapter](compat.md) | Check parser options and uncertainty handling before replacing an evaluator. |

[Public interfaces](api.md) · [Reproducible evaluation results](../benchmarks/release-020.md)
