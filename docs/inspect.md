# Rescore a saved Inspect AI evaluation

Use `verimath/math_answer` to add mathematical grades to a saved `.eval` file. It compares the existing completion to the sample's target. You can keep every original score and write the result to a new file.

From a checkout of RC21 or later with Python 3.11 or later and a Rust toolchain, install the integration with `python -m pip install ".[inspect]"`. If you have a downloaded CI wheel from RC21 or later, use `python -m pip install "./WHEEL_FILENAME.whl[inspect]"` with its actual filename. The ordinary VeriMath install also supports Python 3.10.

~~~sh
inspect score original.eval --scorer verimath/math_answer --model mockllm/model --action append --output-file graded.eval
~~~

The model override lets Inspect initialize a local model for this math-only pass. The scorer reads the saved output and never calls the model. Use a new output filename for each run. For a new evaluation task, pass `scorer=math_answer()` after `from verimath.inspect_ai import math_answer`.

## Try three saved answers

From the checkout, create a log offline and run the command above. The helper prints the denominator alongside the accuracy.

~~~sh
python examples/inspect_saved_log.py original.eval
inspect score original.eval --scorer verimath/math_answer --model mockllm/model --action append --output-file graded.eval
python examples/inspect_saved_log.py --summary graded.eval
~~~

~~~text
math_answer: accuracy 50.0%, 2 scored, 1 unscored
0 sample errors
~~~

The boxed decimal `0.5` matches `1/2`. The sum submitted as `3` differs from `2`. The candidate `x/x` falls outside the supported grammar and stays unscored. Inspect includes the first two answers in accuracy. With zero scored samples, the example displays accuracy as unavailable. [Inspect scoring policy](https://inspect.aisi.org.uk/scoring-policy.html)

## Configure the question

Pass the same rubric you would use with a VeriMath verifier. For example, `math_answer(choices="ABCD")` grades option labels and `math_answer(unit="cm", abs_tol=".01")` accepts an absolute difference of 0.01 cm. The default extraction mode is `completion`. Use `extraction="strict"` for answer-only responses or `extraction="final_line"` for a prescribed final-line format. In the CLI, `-S choices=ABCD` sets the choice labels. Use `-S 'abs_tol=".001"'` to pass a decimal as text in a shell that supports single quoting.

Each item in a multi-value Inspect target is an acceptable alternative. A match earns credit. The scorer records an incorrect answer when every comparison finds a difference. If any comparison is undecided and none match, the result stays unscored. A tuple, set or interval is a single reference string with its corresponding `answer_type`.

Per-sample score metadata includes the one-based reference index, VeriMath status, source side, UTF-8 byte offset and witness when available. All references must parse, including alternatives following a match. An invalid key or exceeded verification limit raises a scoring error. During a new evaluation, Inspect's `fail_on_error=False` preserves sample errors while continuing the run. A rescoring command can exit with an error if a key needs repair. [Inspect score command](https://inspect.aisi.org.uk/reference/inspect_score.html) · [OpenR1 benchmark and recording](../benchmarks/inspect-saved-eval.md)
