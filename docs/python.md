# Python API

Install the stable Python package from PyPI. Run `python -m verimath --version` to identify your installed grader. Each console example starts in a fresh session. [Install VeriMath](install.md) · [More grading rules](#more-grading-rules)

## Choose a grading rule

Choose the rule from the question before reading the submitted answer. For a bare `0.5` with a key of `50%`, use `unit="ratio"` when the question requests a proportion. Use `unit="percent"` when it asks for a percentage. Only the first convention gives credit for that bare number. [Watch both rules run in the notebook](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.51/percentage-rubric.gif)

| What the question provides or asks for | Python entry point | Worked example |
| --- | --- | --- |
| Exact value or algebraic identity | `verify(expected, actual)` | [Compare two answers](#grading-one-answer) |
| All ordered coordinate solutions in a finite set | `Verifier(answer_type="tuple_set")` | [Compare complete solution sets](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/tuple-sets.md) |
| A periodic solution set with an integer index | `Verifier(answer_type="periodic")` | [Compare solution families](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/periodic.md) |
| A rational function whose real domain matters | `Verifier(answer_type="rational_function")` | [Grade a cancelled denominator](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/rational-functions.md) |
| A single complex number | `Verifier(answer_type="complex")` | [Check both components and select the principal root](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/complex-numbers.md) |
| A stated rounding allowance | `Verifier(abs_tol="0.01")` | [Set an absolute error](#grading-with-an-absolute-tolerance) |
| A percentage or proportion | `Verifier(unit="percent")` or `Verifier(unit="ratio")` | [Interpret bare numbers](#grading-percentages-and-ratios) |
| A physical unit such as minutes | `Verifier(unit="min", require_unit=True)` if submissions must name the unit | [Convert quantities](#grading-physical-quantities) |
| A choice of A through D | `Verifier(choices="ABCD")` | [Read a single selection](#grading-multiple-choice-questions) |
| Coordinates, a finite set or an interval | `Verifier(answer_type="tuple")`, `"set"` or `"interval"` | [Declare the answer type](#declaring-the-answer-type) |

When a response includes working, add `completion=True` to the verifier. For a prompt that explicitly prescribes a final line, use `extraction="final_line"`. If the result is ungraded, `result.explain(actual=submission)` can show the place where verification stopped. [Final-answer lines](#grading-a-final-answer-line) · [Read a diagnostic](#showing-a-diagnostic)

## Grading one answer

`verify(expected, actual)` takes two strings and compares complete answers. Both arguments accept keywords. Read `result.equivalent` when deciding a reward and `result.status` when recording why a decision was possible.

~~~pycon
>>> from verimath import verify
>>> result = verify(expected="x < 2", actual="x <= 2")
>>> result.equivalent, result.status
(False, 'not_equivalent')
>>> verify("x/x", "1").equivalent is None
True
>>> verify("|x| <= 1", "x in [-1,1]").equivalent
True
>>> verify("x != 0", "(-inf,0) ∪ (0,inf)").equivalent
True

~~~

| Result field | Meaning |
| --- | --- |
| `equivalent` | `True` for a match, `False` for a mathematical difference, `None` for every other status |
| `status` | A machine-readable string from the table below |
| `message` | A human-readable diagnostic |
| `side` | The affected operand or operation when known, otherwise `None` |
| `offset` | Zero-based UTF-8 byte offset in the original text when available, otherwise `None` |
| `witness` | A distinguishing assignment when available, otherwise `None` |

Using `if result:` raises `TypeError`. Check `result.equivalent is None` before converting a mathematical decision into a numeric score.

| Status | Meaning |
| --- | --- |
| `equivalent`, `not_equivalent` | Exact comparison decided the pair |
| `inconclusive` | Undefined value, incompatible answer types or ambiguous extraction |
| `parse_failure` | The input is malformed |
| `unsupported_expression` | The expression is outside the supported mathematical fragment |
| `resource_limit_exceeded` | The input, work or batch exceeded a configured bound |
| `timeout`, `cancelled`, `internal_execution_failure` | Execution could not complete. Cooperative external cancellation is available through the Rust API. |

For example, the three-byte Unicode minus sign affects where the caret belongs. To locate a byte offset in a Python string, slice the UTF-8 encoding before decoding the prefix.

~~~pycon
>>> from verimath import verify
>>> text = "−1+"
>>> result = verify("1", text)
>>> result.side, result.offset
('actual', 5)
>>> len(text.encode("utf-8")[:result.offset].decode("utf-8"))
3

~~~

## Showing a diagnostic

Use `Result.explain` to display a verdict. Pass the original strings when you want a source excerpt. The marker uses the original operand, including any reasoning block or math delimiters. The line and column count from one. The column counts Unicode code points. The byte offset counts UTF-8 bytes from zero.

~~~pycon
>>> from verimath import Verifier
>>> actual = "数学\nFinal answer: 1/0"
>>> result = Verifier(completion=True).verify("3", actual)
>>> print(result.explain(actual=actual))
[inconclusive] division by zero
  --> actual:2:16 (byte 22)
2 | Final answer: 1/0
  |                ^
>>> print(result.explain())
[inconclusive] division by zero
  --> actual (byte 22)

~~~

For a reference failure, pass `expected=reference`. When both original strings are available, `result.explain(expected, actual)` selects the relevant one. Rendering uses up to 32 source characters on each side of the location and escapes control characters. An operand-size failure has no individual offending token. A scalar/predicate comparison can fail at the level of the whole pair. In those cases the explanation shows the information the engine has. [Inspect an original JSONL row in the CLI](cli.md#inspect-one-row)

## Finding a counterexample

Call `inspect` to get the verdict and, for differing real solution sets, an exact point that belongs to one side. The two booleans tell you which answer contains the point. Pass the rational string to Python’s `Fraction` for further calculation.

~~~pycon
>>> from fractions import Fraction
>>> from verimath import Verifier
>>> grader = Verifier(variable="t")
>>> result, point = grader.inspect("t < 2", "t <= 2")
>>> result.status, point.variable, Fraction(point.value), point.in_expected, point.in_actual
('not_equivalent', 't', Fraction(2, 1), False, True)
>>> key = grader.prepare("t in (1/2,2/3)")
>>> result, point = key.inspect("t != t")
>>> Fraction(1, 2) < Fraction(point.value) < Fraction(2, 3)
True
>>> result, point = grader.inspect("t < 2", "2 > t")
>>> result.equivalent, point
(True, None)

~~~

Inspection uses the configured extraction policy and handles invalid inputs with the same structured verdicts as `verify`. The second item is `None` for equal sets, ungraded pairs and other answer types. An established set mismatch can also return `None` if the remaining work, time or rational size limit prevents producing a point. `Result.witness` continues to expose the existing inexpensive polynomial assignment when available. [CLI example](cli.md#inspect-one-row) · [Independent membership checks and timings](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/membership-witness.md)

## Grading percentages and ratios

Use the question to choose the scale of bare numbers. For “what percent?”, a bare `35` means 35%. For a probability expressed as a fraction, a bare `0.35` means 35%. If a percent sign is printed, it always means one hundredth. [NIST guide, section 7.10.2](https://www.nist.gov/pml/special-publication-811/nist-guide-si-chapter-7-rules-and-style-conventions-expressing-values)

~~~pycon
>>> from verimath import Verifier
>>> percent = Verifier(unit="percent", completion=True)
>>> percent.verify(r"35\%", r"The answer is \(\boxed{35}\).").equivalent
True
>>> percent.verify("35%", "0.35").equivalent
False
>>> probability = Verifier(unit="ratio")
>>> probability.verify("20%", "1/5").equivalent
True
>>> probability.verify("0.2", "20％").equivalent
True
>>> probability.verify("0.2", "20").equivalent
False
>>> Verifier(unit="percent", abs_tol=".05").verify("35%", "35.05%").equivalent
True

~~~

The last example allows 0.05 percentage points of absolute error. In ratio units the same bound is `.0005`. To require the response to name its unit, set `require_unit=True`. A question about percentage *change* also needs a convention for the sign. For example, a box that gives the magnitude of a decrease may omit information needed by a signed-change rubric.

For the CLI, use `verimath --unit ratio "0.2" "20%"`. For JSONL or TRL, set `unit` separately on each question. [OpenR1 measurements and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/percentages.md)

## Grading physical quantities

If the question asks “How many minutes?”, declare `unit="min"`. A bare number then denotes minutes. A student can still submit an equivalent duration in another supported unit.

~~~pycon
>>> from verimath import Verifier
>>> duration = Verifier(unit="min").prepare("45")
>>> [duration.verify(s).equivalent for s in ["45", "3/4 h", "45 h", "45 kg"]]
[True, True, False, False]
>>> labeled = Verifier(unit="min", require_unit=True).prepare("45")
>>> [labeled.verify(s).status for s in ["3/4 h", "3/4", "3/4 fortnight"]]
['equivalent', 'inconclusive', 'unsupported_expression']
>>> Verifier(unit="min", abs_tol="0.01").verify("1 h", "3600.6 s").equivalent
True
>>> from verimath.trl import make_reward
>>> make_reward(unit="min", require_unit=True)(["3/4 h", "45 kg", "45"], ["45"] * 3)
[1.0, 0.0, None]

~~~

When the question allows any unit, keep the unit of the reference in the rubric and set `require_unit=True`. The submitted value then needs its own label. This also works with `completion=True` and `extraction="final_line"`. [Unit vocabulary and grammar](semantics.md#physical-quantities) · [Field evaluation and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/units.md)

On `development/v0.4`, the declared unit also lets you [grade calculations with several labelled quantities](semantics.md#arithmetic-with-physical-quantities). For example, `Verifier(unit="min").verify("90", "1 h + 30 min").equivalent` returns `True`.

## Grading with an absolute tolerance

Set `abs_tol` when the question specifies a maximum absolute error. Pass the bound as a decimal string, and supply the reference and submission in the same units. The default verifier uses exact equality.

~~~pycon
>>> from verimath import Verifier
>>> numeric = Verifier(abs_tol="0.01")
>>> numeric.verify("0.6956", "0.70").equivalent
True
>>> numeric.verify("1", "1.01").equivalent
True
>>> numeric.verify("1", "1.0100000000000001").equivalent
False
>>> numeric.verify("1", "sqrt(2)").equivalent
False
>>> numeric.prepare("1/3").compare(Verifier(abs_tol=".010").prepare("1/3 + 1/100")).equivalent
True

~~~

The reference and submission can also contain square roots and powers of π. Set the tolerance in the units of the question. With a unit suffix, put a compound magnitude in parentheses.

~~~pycon
>>> from verimath import Verifier
>>> circle = "4-2sqrt(3)-pi/6"
>>> Verifier(abs_tol=".00005").verify("0.0123", circle).equivalent
True
>>> Verifier(abs_tol=".0000001").verify("0.0123", circle).equivalent
False
>>> Verifier(unit="cm", abs_tol=".01").verify("314.16", "pi m").equivalent
True

~~~

Use `make_reward(abs_tol="0.01")` for a TRL rollout that shares a bound. For a dataset with different policies per question, supply `abs_tol` in the relevant JSONL rows. [CLI examples](cli.md#absolute-error-for-a-numerical-question) · [Supported operands and boundaries](semantics.md#absolute-error)

For a submitted answer explicitly marked as approximate, see the [extraction rules](#reading-an-approximate-submission).

### When the reference is approximate

An error allowance is measured from the mathematical answer. Centering it on an approximate key can change a grade. For example, the cube root of 30 lies between 3.10723 and 3.10724, as cubing the endpoints confirms. The submission `3.108` is within `0.001` of every value in that interval. Applying the same tolerance directly to the published key `755/243` rejects it.

The runnable `BoundedReference` example takes two trusted rational bounds and an absolute tolerance. It returns `True` when every possible reference accepts the submission, `False` when every possible reference rejects it, and `None` when the bounds or the submission leave the grade undecided. Supply bounds no farther apart than twice the tolerance so the endpoints’ acceptance intervals overlap. [Example](../examples/bounded_reference.py) · [Independent evaluation and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mu-math.md)

## Reusing references

Use `Verifier(completion=True)` when the candidate is model output containing a terminal box. The expected answer always uses strict mode. A prepared reference holds the configuration with which it was created.

~~~pycon
>>> from verimath import Verifier
>>> grader = Verifier(workers=2, completion=True)
>>> half = grader.prepare("1/2")
>>> half.verify(r"Final: $\boxed{0.5}$.").equivalent
True
>>> half.compare(grader.prepare("2/4")).equivalent
True
>>> [r.equivalent for r in grader.verify_batch([("1/2", ".5"), ("1", "1/0")])]
[True, None]

~~~

`verify_batch` accepts a list of `(expected, actual)` string pairs and returns a list in input order. Individual operand failures stay at their positions. A rejected batch or a failed explicit `prepare` raises `VerificationError`. Its `result` attribute carries the same diagnostic fields as a grading result.

~~~pycon
>>> from verimath import VerificationError, Verifier
>>> try:
...     Verifier().prepare("1/0")
... except VerificationError as error:
...     print(error.result.side, error.result.status)
expected inconclusive

~~~

The verifier admits up to 4,096 pairs and 8 MiB total input per batch. One verifier admits one batch at a time. Scalar and prepared calls can run concurrently. Constructor keywords include `extraction`, `completion`, `workers`, `cache_size`, `input_bytes`, `depth`, `tokens`, `bits`, `degree`, `work` and `timeout_ms`. An invalid worker count such as zero raises `ValueError`. A negative value for an unsigned limit raises `OverflowError`. [Defaults, ceilings and concurrency behavior](architecture.md)

## Grading a stream of pairs

Pass a generator, a list or another iterable of `(expected, actual)` pairs to `verify_iter`. This works with a file reader or a dataset that cannot fit in memory. Supply a reusable verifier to select extraction, limits and worker count.

~~~pycon
>>> from verimath import Verifier, verify_iter
>>> rows = (("1/2", answer) for answer in [".5", "2", "x/x"])
>>> [r.equivalent for r in verify_iter(rows, verifier=Verifier(workers=2))]
[True, False, None]

~~~

For a JSON Lines file with your own column names, keep the file open while consuming the results.

~~~python
import json
from verimath import Verifier, verify_iter

grader = Verifier(extraction="gsm8k", workers=4)
with open("predictions.jsonl", encoding="utf-8") as source:
    pairs = ((r["answer_key"], r["response"]) for r in map(json.loads, source))
    for result in verify_iter(pairs, verifier=grader):
        print(result.status)
~~~

The iterator starts reading on the first `next()`. The default batch size is 128 pairs. Use `batch_size=1` for a live producer that must see each verdict before sending another row. Sizes from 1 through 4,096 are valid. The iterator also limits batches by input bytes. At a byte boundary it can read one pair ahead. An oversized single operand receives a diagnostic in its original position. A malformed pair raises `TypeError` with a one-based row number. If the producer raises, preceding valid pairs are yielded before its exception propagates. A competing native batch on a shared verifier can raise `VerificationError`. [Timing and memory measurements](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/stream.md)

## Grading Markdown answers

Completion mode accepts bold answer headings and hash headings such as `### Final Answer`. A second declaration makes the completion ambiguous. For example, a training callback using the default reward policy skips the conflicting row.

~~~pycon
>>> from verimath import Verifier
>>> grader = Verifier(completion=True, choices="ABCD")
>>> grader.verify("A", "**Answer:** (A)").equivalent
True
>>> grader.verify("A", "### Final Answer\n(A)").equivalent
True
>>> grader.verify("A", "### Final Answer\nB\nFinal answer: A").status
'inconclusive'
>>> grader.verify("A", "**Answer:** B\nFinal answer: A").status
'inconclusive'

~~~

## Grading GSM8K model solutions

Pass the original annotated answer string as the key. The public test set ends its answers with `####` and the accompanying archive of model solutions uses `A:`. The grader accepts both. The TRL reward callback can take the same annotated keys.

~~~pycon
>>> from verimath import Verifier
>>> from verimath.trl import make_reward
>>> key = "Four cases at 300 each.\n#### 1,200"
>>> g = Verifier(extraction="gsm8k")
>>> g.verify(key, "I counted 12 hundreds.\nA: 1200.00").equivalent
True
>>> make_reward(extraction="gsm8k")(["#### 1199", "Still calculating."], [key, key])
[0.0, None]

~~~

[Dataset replay and comparison](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/gsm8k.md) · [Complete numeric grammar](semantics.md#gsm8k-numeric-records)

## Grading a final answer line

If you write the model prompt, ask it to end with exactly one line of the form `Final answer: <expression>`. Select `final_line` to enforce that format. Missing or repeated final markers abstain. This works with scalar results, prepared references, batches and TRL.

The verifier sends a final marker inside an unfinished code example to review. [Example](#unfinished-code-examples)

~~~pycon
>>> from verimath import Verifier
>>> from verimath.trl import make_reward
>>> key = Verifier(extraction="final_line").prepare("3")
>>> key.verify("Trying \\boxed{9}.\nFinal answer: 3").equivalent
True
>>> key.verify(r"Do not submit \boxed{3}.").status
'inconclusive'
>>> key.verify("Final answer: 2\nFinal answer: 3").equivalent is None
True
>>> make_reward(extraction="final_line")(["Final answer: 3", "Final answer: 2", "3"], ["3"] * 3)
[1.0, 0.0, None]

~~~

`Verifier()` uses `strict`. `Verifier(completion=True)` and `Verifier(extraction="completion")` select the same flexible policy. Specify one of these keywords. `make_reward()` defaults to completion mode. [Extraction grammar](semantics.md#extraction)

## Declaring the problem's variable

For several named scalar values in v0.2.0, use `Verifier(assignments="width,height")`. For example, `verify("width=3,height=4", "height=4,width=3")` on that verifier accepts, while an omitted width requires review. [Named assignment examples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/assignments.md)

In v0.2.0, `Verifier(variable="θ").verify("2θ", r"\theta+\theta").equivalent` returns `True`. Use the Unicode letter in the configuration and either notation in the answer. [Examples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/greek-variables.md)

Pass a single lowercase letter with `Verifier(variable="t")`. Both inputs and all cached references share that declaration. The command-line equivalent is `verimath --variable t "t <= 1" "t in (0,1]"`. A TRL callback for the same problem uses `make_reward(variable="t")`.

~~~pycon
>>> from verimath import Verifier
>>> elapsed = Verifier(variable="t")
>>> elapsed.verify("t <= 1", "t in (0,1]").equivalent
False
>>> elapsed.verify("t^2", "x^2").status
'unsupported_expression'
>>> elapsed.verify("t", "t+1").witness
't = 0'

~~~

An integer or decimal coefficient can sit directly before the declared variable. Powers apply to the variable first. A slash earlier in the same product requires explicit multiplication. Use an explicit `*` with a variable named e.

~~~pycon
>>> from verimath import Verifier
>>> grader = Verifier(variable="n")
>>> grader.verify("(n+1)^2", "n^2+2n+1").equivalent
True
>>> grader.verify("0.5*n", ".5n").equivalent
True
>>> grader.verify("0.5*n", "1/2n").status
'unsupported_expression'

~~~

## Declaring the answer type

The verifier accepts `answer_type`. Obtain the type from the question. Coordinates use ordered tuples, finite lists of distinct solutions use sets, and ranges of real values use intervals. A single response can be valid under more than one interpretation.

~~~pycon
>>> from verimath import Verifier
>>> point = Verifier(answer_type="tuple").prepare("(1/2,2)")
>>> point.verify("(.5,2)").equivalent
True
>>> point.verify("(2,.5)").equivalent
False
>>> solutions = Verifier(answer_type="set")
>>> solutions.verify(r"\{1/2,\sqrt{8}\}", "{2sqrt(2),.5,.5}").equivalent
True
>>> interval = Verifier(answer_type="interval", variable="t")
>>> interval.verify("(0,1)", "0 < t < 1").equivalent
True
>>> interval.verify("(0,1)", "0 <= t < 1").equivalent
False
>>> from verimath.trl import make_reward
>>> make_reward(answer_type="tuple")(["(2,1)", "(1,2)", "2"], ["(2,1)"] * 3)
[1.0, 0.0, None]

~~~

Use `python -m verimath --answer-type set "{1,2}" "{2,1}"` for a single pair. Use `"answer_type":"tuple"` in a JSON Lines record for a coordinate question. Each tuple or finite set accepts up to 64 numeric entries. [Full grammar](semantics.md#declaring-the-answer-type) · [Model-answer evaluation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/answer-types.md)

In v0.2.0, the same set rubric also accepts unions, intersections, differences and finite filters. For example, `solutions.verify("{2}", "{x in {-1,2} | -1<x<=2}").equivalent` returns `True`. [Set expressions and limits](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/finite-set-operations.md)

For whole numbers followed by fractions, see [mixed numbers](#grading-mixed-numbers) and [mixed quantities](#mixed-numbers-with-units-or-a-tolerance).

## Grading ordered ratios

Use an ordered ratio when the question specifies relative amounts in a known order. For a recipe that lists flour, sugar and butter in that order, positive rescaling preserves the answer.

~~~pycon
>>> from verimath import Verifier
>>> recipe = Verifier(answer_type="ratio").prepare("3:2:1")
>>> recipe.verify("1.5 : 1 : .5").equivalent
True
>>> recipe.verify("2:3:1").equivalent
False
>>> Verifier(answer_type="ratio").verify("3:5", r"\frac{3}{5}").equivalent
True
>>> recipe.verify("0:0:0").status
'inconclusive'

~~~

A quotient expresses first part divided by second part. Individual zero parts are allowed. An all-zero list has no proportions. Use this rubric when the order is meaningful. For percentages use `unit="percent"` or `unit="ratio"` according to the question's scale. [Mathematical contract](semantics.md#ordered-ratios) · [Field evaluation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/ratios.md)

## Using TRL

Pass `choices="ABCD"` to `make_reward` for a rollout of single-choice questions sharing those labels. For mixed datasets, select the grader using the question's declared answer format. A numeric answer and an option letter can be compared only when the dataset supplies a mapping between them.

Pass `make_reward()` to a trainer as `reward_funcs` and include a `ground_truth` string per completion. Conversational inputs must end in an assistant message whose content is text. The installed adapter splits a rollout across native batches as needed.

~~~pycon
>>> from verimath.trl import make_reward
>>> reward = make_reward()
>>> reward(completions=[[{"role": "assistant", "content": "2"}]], ground_truth=["1"])
[0.0]
>>> reward(completions=["x/x"], ground_truth=["1"])
[None]

~~~

The default policy raises on reference and operational failures. Pass a callable as `on_ungraded` to inspect `Result` and select your own reward policy. [CPU trainer example](../examples/trl_cpu_smoke.py) · [Supported mathematical grammar](semantics.md)

### Train on generated numeric choices

When a model writes `B. 0.50`, you can check both parts against the question. The example below uses four option values in A–D order and a letter answer key. It accepts a completed `B. 0.50` for option B valued at `2/4`. It leaves `A. 0.50` ungraded if option A is `1/4`. Missing end-of-sequence tokens, conflicting values, multiline answers and unsupported text also return `None`. Invalid question data raises an error. The callback accepts plain or conversational TRL completions. [Callback source](../examples/trl_numeric_choices.py)

~~~python
from examples.trl_numeric_choices import make_numeric_choice_reward

reward = make_numeric_choice_reward(tokenizer.eos_token_id)
# Dataset columns for this question:
# ground_truth="B", option_values=["1/4", "2/4", "3/4", "4/4"]
trainer = GRPOTrainer(model=model, processing_class=tokenizer, args=config,
                      train_dataset=questions, reward_funcs=reward)
~~~

When the question asks for a number and two options can represent the same answer, set `score_by="value"`. For example, if B is `2/7` and the key is C for `10/35`, either letter earns full credit. A completed `B. 2/5` still goes to review because its number contradicts B. Supply the option values in the order of the letters in `choices`. Use the default `score_by="label"` when the task requires a particular letter or representation. [Four worked examples and the effect on training](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mixed-rewards.md#when-two-choices-have-the-same-value)

~~~python
reward = make_numeric_choice_reward(tokenizer.eos_token_id, choices="ABCDE", score_by="value")
~~~

To run a complete example, use a checkout with Python 3.12 and the [public VeriMath wheel](../README.md#get-your-first-verdict). These extra dependencies are needed only for training. The first run downloads a pinned SmolLM2-135M-Instruct snapshot, including 269 MB of weights. For offline use, pass `--model-dir PATH_TO_SNAPSHOT`.

~~~sh
python -m pip install trl==1.19.0 transformers==5.25.0 torch==2.15.0 accelerate==1.16.0 datasets==5.2.0 tokenizers==0.23.3
python examples/trl_generated_step.py
~~~

The trainer samples six replies per question and updates the final transformer block on CPU. The example checks all 24 advantages at the loss function, including replies TRL shuffled. [Trainer example](../examples/trl_generated_step.py) · [Benchmark and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mixed-rewards.md#training-on-model-generated-replies)

To run the same example on one NVIDIA GPU, install a CUDA build of PyTorch in a fresh environment with the public VeriMath wheel. These commands use the versions tested on Windows x64 with an 8 GB RTX 4060 Laptop GPU.

~~~sh
python -m pip install torch==2.11.0 --index-url https://download.pytorch.org/whl/cu128
python -m pip install trl==1.19.0 transformers==5.25.0 accelerate==1.16.0 datasets==5.2.0 tokenizers==0.23.3
python examples/trl_generated_step.py --device cuda --seeds 43 44 45 --output gpu-results.json
~~~

The JSON records the generated answers, token IDs, grades, training advantages, elapsed time and peak GPU memory allocated by PyTorch. Pass `--device cpu` to run the same configuration on the CPU. Each trial starts from the original weights. [CPU and GPU results](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mixed-rewards.md#training-on-one-laptop-gpu)

## Training on mixed question types

Use `make_reward_from_columns()` when questions in a training dataset have different rubrics. Pass the callback as `GRPOTrainer(..., reward_funcs=reward)`. Keep `ground_truth` and the rubric fields in the dataset. GRPO passes those columns alongside each group of completions. [TRL reward-function interface](https://huggingface.co/docs/trl/grpo_trainer#using-a-custom-reward-function)

~~~pycon
>>> from verimath.trl import make_reward_from_columns
>>> reward = make_reward_from_columns()
>>> reward(completions=["3/4 h", "C", "45"], ground_truth=["45", "B", "45"],
...        unit=["min", None, "min"], require_unit=[True, None, True],
...        choices=[None, "ABC", None])
[1.0, 0.0, None]

~~~

The first row accepts the converted duration. The second rejects the wrong choice. The third skips a duration missing its required unit. In Hugging Face Datasets, use null entries for settings that do not apply to a row. Column lengths must match the number of completions. The supported names are `unit`, `require_unit`, `abs_tol`, `choices`, `variable`, `answer_type` and `extraction`. Each row starts from exact math with completion extraction. Use `"strict"`, `"final_line"` or `"gsm8k"` in the extraction column to change how a submitted answer is read.

For one shared rubric, `make_reward(unit="min")` keeps that policy for every row and ignores dataset metadata. Both callbacks accept the same `on_ungraded` function. Invalid settings raise an error. Results and calls to `on_ungraded` follow rollout order even when different rubrics are interleaved.

The mixed callback keeps up to 16 recent rubric configurations and checks each group within the native limits of 4,096 pairs and 8 MiB per batch. The default uses one worker on the calling thread. `make_reward_from_columns(workers=4)` allows up to four native worker threads per cached configuration. [Measured tradeoff](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mixed-rewards.md) · [Offline CPU optimizer example](../examples/trl_cpu_smoke.py)

## Grading multiple-choice questions

Choice graders accept 2–26 distinct uppercase ASCII letters as the question's labels. A verifier takes either `choices` or `variable`. A choice reference is one label, optionally parenthesized, wrapped in a supported text command or boxed. A candidate must select exactly one declared option. Matching labels are equivalent and distinct allowed labels are different. Case matters. Option values, multi-select questions, and guesses about what a letter means require a separate policy.

~~~pycon
>>> from verimath import Verifier
>>> options = Verifier(choices="ABCD", completion=True)
>>> key = options.prepare("B")
>>> [key.verify(answer).equivalent for answer in ["(B)", r"\text{C}", "B or C", "E"]]
[True, False, None, None]
>>> key.verify("Working above.\nFinal answer: B").status
'equivalent'
>>> key.verify(r"Do not choose \boxed{B}.").equivalent is None
True

~~~

Use `python -m verimath --completion --choices ABCD B "Final answer: C"` in a terminal. The JSON verdict is `not_equivalent` and the exit code is 1. Rust exposes `Verifier::with_choices(Config::default(), "ABCD")`. Different alphabets on independently prepared references return `inconclusive`. [Full answer-line grammar](semantics.md#single-choice-answers)

## Grading answers with π

<span id="grading-answers-with"></span>

The verifier accepts exact powers and multiples of π. The same expressions work with prepared references, batches and the CLI.

~~~pycon
>>> from verimath import verify
>>> verify(r"39\pi-\frac{13\sqrt{3}}{2}", "13*(6π-sqrt(3))/2").equivalent
True
>>> verify("pi", "3.141592653589793").equivalent
False
>>> verify("1/(pi-pi)", "0").status
'inconclusive'

~~~

See the [exact constant grammar and limits](semantics.md#exact-powers-of-π).

## Exact square roots

Use the usual verifier with a nonnegative rational under each square root. Cache a reference when several students or model generations answer the same question.

~~~pycon
>>> from verimath import Verifier
>>> key = Verifier(completion=True).prepare("1/(sqrt(3)-sqrt(2))")
>>> key.verify(r"Final: \boxed{\sqrt{3}+\sqrt{2}}.").equivalent
True
>>> key.verify("sqrt(3)-sqrt(2)").equivalent
False
>>> key.verify("sqrt(-2)").status
'inconclusive'

~~~

Rationalized results can be reused as rational coefficients in polynomials. See [supported arithmetic and limits](semantics.md#exact-square-root-constants). On `development/v0.4`, [signed square roots and absolute values](semantics.md#signed-square-roots-and-absolute-values) also support standalone identities such as `sqrt(x^2)` and `abs(x)`.

In v0.2.0, the same verifier grades signed real cube roots and grouped fraction exponents. Check `equivalent` to distinguish a different value from a question that needs review. [Real-root rules](semantics.md#real-cube-roots-and-rational-powers)

~~~python
from verimath import Verifier

grade = Verifier()
assert grade.verify("-1/2", "(-8)^(-1/3)").equivalent is True
assert grade.verify("cbrt(2)", "1.26").equivalent is False
assert grade.verify("0", "0^(-1/3)").equivalent is None
~~~

## More grading rules

### Grading counts

When a question asks how many selections are possible, set `answer_type="count"`. The grader accepts exact counts in TeX or decimal notation.

~~~pycon
>>> from verimath import Verifier, verify
>>> counts = Verifier(answer_type="count", completion=True)
>>> key = counts.prepare(r"\binom{6}{3}")
>>> [key.verify(s).equivalent for s in ["Final answer: 20", "Final answer: 19"]]
[True, False]
>>> verify("3", r"\binom{3}{2}").equivalent is None
True

~~~

Use the ordinary grader for a question that might expect a column vector. In a JSON Lines file, set `"answer_type":"count"` on the counting questions. [Semantics](semantics.md#counting-questions) · [OpenR1 replay](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/binomial-counts.md)

### Reusing several accepted answers

`Verifier.prepare_any` validates a list or tuple of 1–64 keys once. Reuse the returned `PreparedAnswers` for each submission to the same question. For example, a geometry question has two valid surface areas and requires students to state their units.

~~~pycon
>>> from verimath import Verifier
>>> areas = Verifier(unit="cm²", require_unit=True).prepare_any(["22", "94"])
>>> index, result = areas.verify("0.0094 m²")
>>> index, result.equivalent
(2, True)
>>> areas.verify("95 cm²")[1].equivalent
False
>>> areas.verify("94")[1].status
'inconclusive'
~~~

The index starts at 1 and identifies the key that supplied the result. A match or operational failure stops comparison. Otherwise the first undecided comparison takes precedence over the first mismatch. A candidate parsing error points to index 1. If preparing a key raises `VerificationError`, its `reference_index` identifies the rejected key and `result` contains its diagnostic. Editing the original list leaves the prepared answers available in their original order. [Geometry question and both solutions](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/metric-area.md#a-single-key-misses-a-possible-area)

These examples run with the published v0.3.0 Python package. [Build and download options](../README.md#installation)

### Rewarding any of several accepted answers

The verifier accepts a list of reference strings for each question in a TRL `ground_truth` column. Use this when the question permits any one of the listed answers. Choose `answer_type="set"` with a single set-valued key when the student must give every member.

~~~pycon
>>> from verimath.trl import make_reward_from_columns
>>> reward = make_reward_from_columns()
>>> keys = [["22", "94"]] * 4
>>> reward(["22 cm²", "0.0094 m²", "95 cm²", "94"], keys,
...        unit=["cm²"] * 4, require_unit=[True] * 4)
[1.0, 1.0, 0.0, None]

~~~

`make_reward()` accepts the same ground truths with a fixed rubric. A single string remains a single key. For a Hugging Face Dataset with a list-valued column, put lone keys in one-item lists so every row has the same Arrow type. A list or tuple can hold 1–64 answers. This bounds the number of full comparisons per response.

The grader checks the reference answers before awarding credit. Any match earns 1.0, and a difference from every key earns 0.0. An undecided comparison with no match goes to `on_ungraded`. The default policy also surfaces invalid keys and operational failures. The submission must still contain a single unambiguous final answer. Inspect AI accepts the same mathematical alternatives through its target list. [Training example and measurements](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/accepted-answers.md) · [Inspect scorer](inspect.md)

### Grading mixed numbers

Set `answer_type="mixed_number"` when an answer key or a worksheet uses schoolbook fractions. A clock problem asks for the number of minutes before 16:00 and gives its key as a mixed number. The model can give an improper fraction or an exact arithmetic expression.

~~~pycon
>>> from verimath import Verifier
>>> clock = Verifier(answer_type="mixed_number", completion=True)
>>> key = clock.prepare(r"21\frac{9}{11}")
>>> key.verify(r"Final answer: \boxed{\dfrac{240}{11}}").equivalent
True
>>> key.verify("21 8/11").equivalent
False
>>> clock.verify("-2 1/3", "-7/3").equivalent
True

~~~

Use `python -m verimath --answer-type mixed_number "2 1/4" "9/4"` from the CLI. A JSONL record can set `"answer_type":"mixed_number"` for an individual question. [Grammar](semantics.md#mixed-numbers) · [Field evaluation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mixed-numbers.md)

### Mixed numbers with units or a tolerance

The verifier can use the mixed-number spelling with a question's declared unit. For the basement pump problem, the key is in hours. The two submissions below give the same duration.

~~~pycon
>>> from verimath import Verifier
>>> pump = Verifier(answer_type="mixed_number", unit="h", require_unit=True, completion=True)
>>> duration = pump.prepare(r"1\frac{3}{4}")
>>> duration.verify(r"The pump time is \(\boxed{\dfrac{7}{4}}\) hours.").equivalent
True
>>> duration.verify("105 min").equivalent
True
>>> duration.verify("105 h").equivalent
False
>>> duration.verify("1 3/4").status
'inconclusive'

~~~

Use `abs_tol="0.01"` if the question permits an absolute error of 0.01 hours. The verifier converts both values to hours before applying the bound. Without a declared unit, the tolerance applies directly to the rational values. A bare reference uses the declared unit even when the candidate must state a unit. [Exact grammar](semantics.md#mixed-numbers) · [Field benchmark](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mixed-quantities.md)

### Reading an approximate submission

The verifier accepts the word `approximately` at the start of a declared answer when `abs_tol` is positive. The configured tolerance determines the grade. Use `extraction="final_line"` when you control the response format and `completion=True` for supported prose declarations.

~~~pycon
>>> from verimath import Verifier
>>> grader = Verifier(abs_tol="0.01", completion=True)
>>> grader.verify("3", "Final answer: approximately 3.01").equivalent
True
>>> grader.verify("3", "The result is approximately 3.02.").equivalent
False
>>> grader.verify("3", "The result might be approximately 3.01.").equivalent is None
True

~~~

The value may be inline, on the next line, or boxed. For an integral or sum, the declaration can name the quantity and state a written accuracy. VeriMath grades the submitted value after `approximately`. The caller supplies the reference independently. [Accepted declarations](semantics.md#approximate-declarations) · [Evaluation and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/mu-math.md#recognizing-approximate-submissions)

### Grading angles

The verifier accepts degree and radian measures. When a geometry question allows either unit, require a label on the final answer. The reference can still use the unit declared by the question.

~~~pycon
>>> from verimath import Verifier
>>> angle = Verifier(unit="deg", require_unit=True).prepare("60°")
>>> [angle.verify(answer).status for answer in ["(pi/3) rad", "60 degrees", "420°", "pi/3"]]
['equivalent', 'equivalent', 'not_equivalent', 'inconclusive']
>>> Verifier(unit="rad").verify("60°", "pi/3").equivalent
True

~~~

If the question specifies a unit for bare numbers, declare it and omit `require_unit`. A bare `pi/3` then denotes π/3 in that unit. Angles are measured on the real line, so an extra full turn changes the answer. [Mixed conventions in real responses](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/angle-units.md)

### Grading areas

Choose the area unit requested by the question. One square meter contains 10,000 square centimeters. An answer in centimeters alone has the wrong dimension. With a required label, a bare number needs review.

~~~pycon
>>> from verimath import Verifier
>>> area = Verifier(unit="square meters", require_unit=True).prepare("1")
>>> [area.verify(value).status for value in ("10000 cm²", "100 cm²", "10000 cm", "1")]
['equivalent', 'not_equivalent', 'not_equivalent', 'inconclusive']
>>> Verifier(unit="cm²", completion=True).verify("22", r"Thus \(\boxed{22}\) square centimeters.").equivalent
True

~~~

Use `abs_tol` when the question allows an absolute error. A tolerance of `".01"` with `unit="m²"` permits a difference of exactly 100 cm². [Area grammar](semantics.md#physical-quantities) · [Measured coverage](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/metric-area.md)

## Unfinished code examples

A final answer inside an unfinished Markdown code example receives an `inconclusive` verdict. The byte offset points to the opening fence. Close the fence before giving the answer to have it graded. [Recorded comparison](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/extraction.md#final-markers-inside-unfinished-examples)

~~~pycon
>>> from verimath import Verifier
>>> key = Verifier(extraction="final_line").prepare("3")
>>> key.verify("Example only:\n~~~text\nFinal answer: 3").status
'inconclusive'
>>> key.verify("Example only:\n~~~text\n1 + 2\n~~~\nFinal answer: 3").status
'equivalent'
~~~

## Grading powers of ten

The verifier reads an integer exponent written with a sign, including in a measured quantity. For example, a five-micrometer length can be submitted in scientific notation using meters or millimeters.

~~~pycon
>>> from verimath import Verifier, verify
>>> verify("0.0612", r"6.12 \times 10^{-2}").equivalent
True
>>> length = Verifier(unit="m", require_unit=True).prepare("0.000005")
>>> [length.verify(s).equivalent for s in ("5 × 10^(−3) mm", "5 × 10^-2 mm", "5 × 10^-6")]
[True, False, None]
>>> verify("0", "0^-3").status
'inconclusive'
~~~

## Inclusive inequality signs

The verifier accepts the slanted forms of ≤ and ≥ in Unicode and TeX. The endpoint belongs to the solution set.

~~~pycon
>>> from verimath import verify
>>> verify(r"-1 \leqslant x < 4", "[-1,4)").equivalent
True
>>> verify("x ⩾ 3/2", "x > 3/2").equivalent
False
~~~

## Grading factorials

Use `answer_type="count"` when the question asks for a number of arrangements. In a strict math field, `5!` means 120. In prose, put a terminal factorial inside math delimiters so it is distinguishable from punctuation.

~~~pycon
>>> from verimath import Verifier
>>> orders = Verifier(answer_type="count", completion=True)
>>> [orders.verify("10!/4", s).equivalent for s in ("907200", "1260000")]
[True, False]
>>> [orders.verify("120", s).equivalent for s in ("Final answer: 5!", r"Final answer: \(5!\)")]
[None, True]
~~~

[Factorial rules](semantics.md#counting-questions) · [Review of eight original counting questions](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/factorial-counts.md)

## Grading volumes

The verifier accepts cubic metric units and converts them to litres exactly. Declare the unit the question requests. A bare key uses that unit, and `require_unit=True` sends a bare submission to review.

~~~pycon
>>> from verimath import Verifier
>>> litre = Verifier(unit="L", require_unit=True).prepare("1")
>>> [litre.verify(text).equivalent for text in ("1000 cm³", "1000 cm²", "1000")]
[True, False, None]
>>> box = Verifier(unit="mL", completion=True, require_unit=True)
>>> box.verify("60", r"The prism holds \(\boxed{60}\) cubic centimeters.").status
'equivalent'
>>> box.verify("2*pi", r"\(\boxed{2\pi}\) \(\mathrm{cm}^{3}\).").equivalent
True
~~~

The tolerance, if supplied, is also in the declared unit. With `unit="L"` and `abs_tol=".001"`, an error of exactly one cubic centimetre lies on the accepted boundary. [Volume definitions](semantics.md#physical-quantities) · [Original responses and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/metric-volume.md)

## Grading speeds

When a question asks for a speed in kilometres per hour, declare `km/h`. A response in metres per second can earn credit through exact conversion. Set `require_unit=True` when the student must supply the label.

Requires VeriMath 0.2.0 or later.

~~~pycon
>>> from verimath import Verifier
>>> speed = Verifier(unit="km/h", require_unit=True).prepare("72")
>>> [speed.verify(text).equivalent for text in ("20 m/s", "19 m/s", "72")]
[True, False, None]
~~~

[Reviewed travel questions and benchmark](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/metric-speeds.md)
