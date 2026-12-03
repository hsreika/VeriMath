# Can OpenR1 answer keys supply their own grading rules?

On 19 development shards, declaring a real variable whenever exactly one letter made the stored key parse would have added **4,525 decisions**. A labelled check showed that this rule can grant credit for a partial answer and reject a valid alternative. For these data, leave variable declarations to the question author or reviewer. Three reviewed unit declarations recovered six correct answers using the existing v0.1.0 engine. [Results](openr1-v010-reference-audit.json) · [Program](openr1_reference_audit.py)

## What the extra decisions measure

The default verifier reported an unknown variable, function or command in the key for 43,683 source rows representing 38,999 distinct normalized prompts and 88,338 generations. We tested each eligible lowercase letter against the complete, original key under the ordinary parser and resource limits. Exactly one declaration parsed 5,904 rows. The verifier then compared each original model response with its key under that declaration.

| Outcome for those responses | Generations |
| --- | ---: |
| Match | 4,352 |
| Difference | 173 |
| Inconclusive | 5,335 |
| Unsupported expression | 1,952 |
| Parse failure | 264 |
| Resource limit reached | 20 |

The two decision counts measure agreement with stored keys. The study did not assign correctness labels to those 4,525 natural responses. It excluded shard 18 in its entirety, including rows that the full baseline assigns to development. This accounts for the smaller population here. No step reads upstream correctness labels. [Full evaluation and partition](stable.md)

## What a question-level review found

For blind review, we ranked distinct normalized prompts by salted SHA-256, selected the first 64, and retained the first eligible source row for each. The review sheet contains only the question and its key. Nine of the 64 keys became parseable under a unique declaration. Six of those keys omit a condition, a requested part, or a requested minimizer. One gives a single example among many valid periods. One uses Euler's number where the inferred declaration treats `e` as an indeterminate. One is a genuine single-parameter fill-in question.

The seven controlled submissions below test whole-question credit. They were selected to illustrate specific problems, so their error counts cannot estimate a population error rate. The checks judge final answers only. The rows and shards are zero-based.

| Source (shard/row) | Submission | Whole-question review |
| --- | --- | --- |
| 4/364 | Maximum sum is always `2n/3` | Incorrect. For four points the only configuration is zero. Rotate a maximal label M to the first position. Its two predecessors must be 0 and M. In either order, the absolute-difference recurrence forces M = 0. The unconditional formula earns credit under the inferred rule. |
| 9/4490 | `4c` is a period | Correct. Substituting a = x + c/2 and b = c/2 into the stated functional equation gives f(x+c) = −f(x). Both 2c and 4c are periods. The rule rejects 4c. |
| 8/11044 | `m=2`, or just `2` | Both fill the blank correctly. A power function has coefficient one, giving m = 2 or 3, and the cubic enters the third quadrant. The inferred rule accepts the assignment and abstains on the bare number. |
| 8/7443 | `m=2` alone | Incomplete. It solves part two. The first expression simplifies to ab² − 3ab, which evaluates to 5 at the given values. The rule credits the single assignment. |
| 16/3587 | `7a²−4a` alone | Incomplete. The other requested expression is m⁹ − m⁹ = 0. The rule credits the answer to only the second part. |
| 16/2671 | Maximum area is `(r²−1)/2` for all positive r | Incorrect. At r = 1/2 this gives −3/8, although triangle area is nonnegative. The original key also contains unsupported juxtaposition, so both policies send it to review. |

Run the independently labelled controls without downloading the dataset. Three submissions receive false credit and one valid answer loses credit under the proposed policy. The other outcomes are one correct acceptance, one correct answer left ungraded and one invalid reference. [Runnable controls](../examples/openr1-reference-controls.jsonl) · [Recorded CLI run](../examples/openr1-reference-audit.cast)

~~~sh
python -m verimath check-labels examples/openr1-reference-controls.jsonl
~~~

## A narrower way to recover correct answers

The same blind sample contained three questions with units supported by the existing verifier. Each question gives enough information to justify its unit and check the answer independently. We applied the reviewed rule to both complete model generations for each question. All six moved from an unsupported key to a correct match. Each rubric also passed a positive and a negative controlled submission.

| Source | Independent calculation | Rule for unlabelled numbers | Positive and negative controls |
| --- | --- | --- | --- |
| 5/5092 | The 45° angle gives h² − 6 = 5h for the positive triangle height, hence h = 6. The usable area is 5 × 6 / 2 − 4 = 11 km². | Square kilometres | 11,000,000 m² passes. 11 m² fails. |
| 16/6465 | Use affine triangle vertices (0,0), (1,0), (0,1). The three intersections are (12,9)/37, (16,12)/37 and (9,16)/37. Their area ratio is 1/37, giving 1998/37 = 54 cm². | Square centimetres | 5,400 mm² passes. 55 cm² fails. |
| 19/3031 | The remaining red and blue shares of the original jar are 1/16 and 9/16. Red beans make up 10% of the remainder. | Percent | 10% passes. A bare 0.1 means 0.1% and fails. |

These are three selected rubrics. Their results justify those particular configurations. They do not establish the accuracy of deriving units automatically from arbitrary question text.

## Reproduce the review

Use the v0.1.0 Python package, Python 3.11+ and PyArrow. Download the pinned data using the full baseline instructions. The program verifies the 19 source files against the recorded SHA-256 values. Generate a blind review sheet first. The second command reads all generations on those shards and produces the status counts, selected locators and controlled outcomes. [Data and revision](openr1-v010-shards.json)

~~~sh
python benchmarks/openr1_reference_audit.py data/openr1/all --review-sheet blind-questions.json
python benchmarks/openr1_reference_audit.py data/openr1/all --output audit.json
~~~
