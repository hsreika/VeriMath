# Grading a JSON Lines file

The standalone download includes `answers.jsonl`. Run `./verimath batch --completion answers.jsonl` from the extracted folder, or `.\verimath.exe batch --completion answers.jsonl` on Windows. [Get the standalone CLI](rust.md#run-the-standalone-cli)

Install the stable Python package and download the example file into your working directory. From a repository checkout, the same file is at `examples/answers.jsonl`. The standalone Rust executable accepts the same arguments. [Installation](../README.md#get-your-first-verdict) · [Download the example](https://raw.githubusercontent.com/hsreika/VeriMath/v0.1.0/examples/answers.jsonl)

~~~sh
python -m verimath batch --completion answers.jsonl > verdicts.jsonl
~~~

The example grades a fraction, catches a missing endpoint, accepts a selected option and leaves an ambiguous selection for review. Results go to `verdicts.jsonl`. The terminal shows the run summary.

~~~json
{"rows":4,"invalid_records":0,"statuses":{"equivalent":2,"not_equivalent":1,"unsupported_expression":1}}
~~~

## Input

Supply one UTF-8 JSON object per line. The file is optional. With no file, or with `-`, the command reads standard input. Use `--` before a filename starting with a dash. Quoting follows your shell's rules.

| Field | Meaning |
| --- | --- |
| `expected` | Required answer key. Supply a string, or an array of 1–64 strings if any one key is acceptable. Each key uses the rubric's reference parser. |
| `actual` | Required string. Use JSON escapes for line breaks inside a model completion. |
| `id` | Optional string or integer from −2⁶³ through 2⁶⁴−1. Missing or null IDs are omitted from the output. |
| `assignments` | In v0.2.0, a comma-separated list of required scalar fields such as `"width,height"`. Use `--assignments width,height`. Keys can also supply a [unique rational linear system](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/named-systems.md). |
| `extraction` | Optional string. Selects `strict`, `completion`, `final_line` or `gsm8k` for this row. The command defaults to strict. |
| `completion` | Optional boolean. Selects completion or strict mode. Supply only one extraction option per row. |
| `variable` | One lowercase ASCII letter for a real variable. The default math domain uses `x`. VeriMath v0.2.0 also accepts a declared Greek character such as `θ`. |
| `answer_type` | Selects `auto`, `count`, `interval`, `mixed_number`, `ratio`, `tuple` or `set` for a mathematical question. VeriMath v0.2.0 also supports [`complex`](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/complex-numbers.md), [`rational_function`](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/rational-functions.md) and [`linear_factorization`](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/named-polynomials.md). |
| `abs_tol` | Maximum absolute error as a decimal string. The verifier supports exact submissions containing π and square roots. |
| `unit` | Unit of the key and bare numbers, such as `min` or `cm`. The verifier accepts `percent` and `ratio`. Use `deg` and `rad` for angles. |
| `require_unit` | Set to `true` to require a unit on the submitted value. |
| `choices` | Two or more distinct uppercase ASCII letters from the question's allowed labels, such as `"ABCD"`. |

A row can set either `variable` or `choices` to override the domain selected on the command line. For example, within a math dataset, set `"choices":"ABCD"` only on questions with those four options. Additional metadata fields are ignored. The reader accepts LF or CRLF, an initial UTF-8 BOM and a final line without a newline.

Use `python -m verimath batch --gsm8k --review answers.jsonl` to grade original GSM8K solution text. Put the reference answer in `expected` and the model response in `actual`. [Format and Python examples](python.md#grading-gsm8k-model-solutions)

For runs prompted to end with exactly one `Final answer: <expression>` line, use `python -m verimath batch --final-line answers.jsonl`. A missing or duplicate marker produces an inconclusive verdict. [Prompt and Python examples](python.md#grading-a-final-answer-line)

For a mixed worksheet, declare the question's type in each input record. With `python -m verimath batch` the verifier reports a ratio match, a coordinate mismatch, a set match and an interval match, in that order.

~~~jsonl
{"id":"mix","answer_type":"ratio","expected":"1:2:3","actual":"2:4:6"}
{"id":"point","answer_type":"tuple","expected":"(1,2)","actual":"(2,1)"}
{"id":"roots","answer_type":"set","expected":"{1,2}","actual":"{2,1,2}"}
{"id":"range","answer_type":"interval","variable":"t","expected":"(0,1)","actual":"0<t<1"}
~~~

`--answer-type` sets the file default. A row can override the variable, the mathematical type or both. Providing `choices` switches that row to single-choice grading. A row with both `choices` and a mathematical setting yields `invalid_record`.

## Results and review

### Grading several accepted answers

A row can use `"expected":["22","94"]` for a question with two valid surface areas. Each graded array row includes a one-based `reference_index`. With `"unit":"cm²"`, a submission of `"0.0094 m²"` matches key 2. Use a single set-valued key with `"answer_type":"set"` when the submission must contain every member.

~~~sh
python -m verimath batch examples/alternative-keys.jsonl
python -m verimath explain --line 1 examples/alternative-keys.jsonl
python -m verimath check-labels examples/alternative-keys.jsonl
~~~

The example's final row deliberately includes an incorrect field-goal count as an accepted key. The label check reports `false_accept` at reference 2 and exits with code 1. Removing that key makes all three reviewed grades agree. [Example input](../examples/alternative-keys.jsonl) · [Passage calculations](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/accepted-answers.md#four-checks-against-the-passages)

Keys are validated in order before the submission is graded. An invalid mathematical key returns an expected-side diagnostic at its index. During comparison a match or operational failure takes precedence. Otherwise the first undecided comparison precedes the first mismatch. A candidate parsing failure selects key 1. `explain --line` uses the selected key for source offsets and optional witnesses. [Timed replay and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/shared-candidate.md#grading-json-lines-files)

### Reading the output

Each stdout record contains the one-based physical line number and the supplied ID when available. A successfully decoded question produces a `result` with the same fields as Python's `Verifier.verify`. For example, the ambiguous selection in the sample has status `unsupported_expression`. Mathematical mismatches have status `not_equivalent`. When both answers fail, VeriMath checks the reference first.

Malformed input produces an `error` with a code and message. A blank line, missing string, invalid JSON or invalid options produces `invalid_record`. The reader drains an oversized line and reports `record_too_large`. It continues at the next physical line and flushes each verdict as soon as it is ready. The record cap is 1 MiB of encoded bytes excluding the LF. The mathematical limit is 65,536 UTF-8 bytes per decoded operand.

To collect malformed rows and questions the grader could not decide, run the following on the result file with jq installed.

~~~sh
jq -c 'select(.error or (.result.status != "equivalent" and .result.status != "not_equivalent"))' verdicts.jsonl
~~~

After consuming the input, the CLI writes the row count, invalid-record count and status counts to stderr. Exit **0** means the run completed with ordinary decisions or abstentions. Exit **2** flags malformed records, resource exhaustion, cancellation, timeout, engine failure or an I/O error. Inspect the row results even after an exit of 2. On a file or pipe failure, an error message can replace the final summary. Single-pair mode still returns **1** for a mathematical mismatch.

For a quantity whose key uses a schoolbook mixed number, use `python -m verimath --answer-type mixed_number --unit h "1 3/4" "105 min"`. In a JSONL file, put `"answer_type":"mixed_number"` and `"unit":"h"` on the same row. Mixed-number notation can also supplement an inherited unit, or an inherited mixed-number rubric can take a row-specific unit. To select ordinary quantity notation on one row of a mixed-number run, give that row its unit and `"answer_type":"auto"`. [Python examples](python.md#mixed-numbers-with-units-or-a-tolerance)

## Grading with multiple workers

Use several CPU cores for a large file. The worker setting applies to the entire command. Each row still uses its own declared grading options.

~~~sh
python -m verimath batch --workers 4 --review answers.jsonl > verdicts.jsonl 2> review.json
~~~

The default is one worker. Values from 1 through 16 are supported. With multiple workers, the reader groups up to 256 complete records already available in a 512 KiB buffer. Workers decode the JSON and grade contiguous groups. The writer emits the verdicts in physical line order and flushes each one. A lone complete record on stdin can produce a verdict while the producer keeps stdin open. A record spanning buffer boundaries uses the ordinary bounded line reader.

Higher counts use more memory for worker threads and grading caches. Short inputs may finish faster at the default. The benchmark includes a four-row example and a full shard at several worker counts. [Timing, memory and reproduction](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/parallel-jsonl.md)

## Review a batch

Add `--review` to produce a ranked report while writing the ordinary verdict file. Use the same grading options you would use for the full dataset.

~~~sh
python -m verimath batch --completion --review answers.jsonl > verdicts.jsonl 2> review.json
~~~

Open `review.json` and look at the `review` array. Each group counts a distinct mismatch or ungraded diagnostic by status, side and message. An `expected` side points to the answer key, and `actual` points to the submission. A null side means the verifier supplied no operand location. Malformed records are grouped by their `error` code. Equivalent rows count toward the usual status totals.

Groups are ordered by descending count, with ties in first-seen order. Each includes up to three physical line numbers from the original file. For example, the four-question sample includes this group.

~~~json
{"status":"unsupported_expression","side":"actual","message":"expected one uppercase option label","count":1,"lines":[4]}
~~~

Follow the example with `python -m verimath explain --completion --line 4 answers.jsonl`. To find more examples of a frequent reason, filter the complete `verdicts.jsonl` by those same fields. The report keeps fixed diagnostic keys and three line numbers per group, including when a dataset repeats the same error many times. A completed run with a row or resource error still supplies the report and exits with code 2. [Measured OpenR1 review and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/batch-review.md)

## Check a grader against reviewed answers

Use `check-labels` before assigning rewards with a new key or rubric. Give it ordinary batch rows with one additional boolean, `is_correct`. A reviewer or an independent calculation supplies that label by deciding whether the submitted answer deserves credit for the question. Include both correct answers and plausible wrong answers.

For example, a question starts with a population of 6 billion. If its key mistakenly starts at 60, the checker can flag both a good answer that loses credit and a wrong answer that earns it. The example also includes a rounded probability key. [Four reviewed rows](../examples/reviewed-answers.jsonl)

~~~sh
python -m verimath check-labels examples/reviewed-answers.jsonl
~~~

This prints three issues to stdout and the following summary to stderr. Each issue includes its physical line, ID when available, label and native verdict or input error. An issue with `false_accept` is wrong credit. An issue with `false_reject` is a wrong penalty. Use `explain --line` with the same grading options to inspect a verdict.

~~~json
{"rows":4,"counts":{"correct_reject":1,"false_accept":1,"false_reject":2}}
~~~

| Exit | Interpretation |
| --- | --- |
| 0 | Every label received its intended decision. |
| 1 | At least one observed decision differed from its label. |
| 2 | Empty input, an invalid record, an unusable reference, an execution failure or an I/O error. This takes precedence over disagreement. |

`ungraded_correct` and `ungraded_incorrect` count abstentions on submissions labelled correct and incorrect. `invalid_reference` identifies an unusable key. `execution_failure` includes time and resource limits. `invalid_record` covers malformed input, invalid settings and missing or invalid labels. The summary omits categories with zero rows. [GSM8K and OpenR1 results](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/check-labels.md)

Try `python -m verimath check-labels examples/openr1-key-echoes.jsonl` to see three false accepts caused by erroneous keys. The command exits with status 1 and identifies all three rows. The source review also exports 15 labelled full responses and a separate question-only packet for independent annotation. [OpenR1 key review](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/rational-key-review.md)

### Expecting human review

Use `expected_decision` when the rubric sometimes calls for a person to review the answer. For example, a student submitted “2” on a question requiring a length and its unit.

~~~json
{"expected":"2","actual":"2","unit":"m","require_unit":true,"expected_decision":"review"}
~~~

This counts as `correct_review` and exits with code 0. If the grader awards credit, the issue is `unexpected_accept`. If it rejects the answer, the issue is `unexpected_reject`. A broken key or an execution failure still exits with code 2.

Each row takes exactly one label. Use `is_correct` with a boolean, or `expected_decision` with `"equivalent"`, `"not_equivalent"` or `"review"`. You can mix the two formats on different rows. To try the labelled examples, run `python -m verimath check-labels examples/grading-rubrics.jsonl` from a source checkout. [Examples and grading rationales](../examples/grading-rubrics.jsonl) · [Recorded demonstration and results](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/check-labels.md#when-review-is-the-expected-decision)

## Absolute error for a numerical question

Pass `--abs-tol` for a common absolute-error bound or supply a decimal string in a row's `abs_tol` field. This example compares a reported trapezoidal approximation with a reference at the precision specified by the exercise.

~~~sh
python -m verimath explain --abs-tol 0.01 0.6956 0.70
~~~

~~~text
[equivalent] within absolute tolerance
~~~

~~~jsonl
{"id":"approximation","expected":"0.6956","actual":"0.70","abs_tol":"0.01"}
{"id":"exact-fraction","expected":"1/3","actual":"0.33","answer_type":"auto"}
~~~

In a mixed file, each line inherits the command's default unless it supplies a grading domain. A row may select numeric settings, `choices`, or the mathematical settings `answer_type` and `variable`. Numeric rows can include `answer_type="mixed_number"` for schoolbook fraction notation. [Python API](python.md#grading-with-an-absolute-tolerance)

## Physical quantities

Declare the reference unit using `--unit`. The first command accepts the duration. The second points to the missing unit and exits with code 2.

~~~sh
python -m verimath explain --unit min --require-unit 45 "3/4 h"
python -m verimath explain --unit min --require-unit 45 "3/4"
~~~

A dataset can carry a different rubric per question. These rows accept a converted duration, reject a mass submitted for a length, and leave a missing label ungraded.

~~~jsonl
{"id":"duration","expected":"45","actual":"3/4 h","unit":"min"}
{"id":"length","expected":"2","actual":"2 kg","unit":"m"}
{"id":"label","expected":"1","actual":"1","unit":"L","require_unit":true}
~~~

Rows inherit each numeric setting separately. For example, with `batch --unit min`, a row containing only `"abs_tol":"0.01"` uses a tolerance of 0.01 minute. A row may set `"require_unit":false` to accept bare values when the command requires labels. A row with only `"answer_type":"auto"` switches to ordinary math and clears the numeric settings. A row with both `"unit":"min"` and `"answer_type":"auto"` uses ordinary quantity notation. [Quantity grammar](semantics.md#physical-quantities)

## Inspect one row

Run `verimath explain` with an expected and an actual answer to print a human-readable verdict. Use the same variable, answer type and extraction policy as during grading.

~~~sh
python -m verimath explain --answer-type interval "(0,1)" "0 < x < 1"
python -m verimath explain --final-line "3" "Final answer: 1/0"
~~~

The CLI shows a concrete value for differing solution sets when one fits the remaining budget. For example, `python -m verimath explain --variable t "t < 2" "t <= 2"` exits with code 1 and prints `t = 2 belongs only to the submitted solution set`. Inspecting a dataset row uses that row’s variable and extraction policy. [Programmatic inspection](python.md#finding-a-counterexample)

When batch output identifies a row to review, supply its physical line number and the **original input file**. For example, to inspect the fourth question in the downloadable sample, run the command below.

~~~sh
python -m verimath explain --completion --line 4 answers.jsonl
~~~

The heading includes the line number and its ID when available. The explanation points into the original reference or model answer. Earlier rows are skipped without grading. The command finishes as soon as it reads the selected row, including when reading from a pipe. An oversized selected row or an invalid record produces its row error. A line number past the end reports how many lines were present. Single-result exit codes apply: **0** for a match, **1** for a mismatch and **2** for an ungraded answer or command error. [Python rendering](python.md#showing-a-diagnostic) · [Measured inspection time](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/diagnostics.md)
