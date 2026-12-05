# Checking named scalar answers

The v0.2 development grader accepts `height=4,width=3` for a key of `width=3,height=4` when the question declares `assignments="width,height"`. Swapping the values produces a mismatch. Submitting just `width=3` requires review. The same declaration works with `Verifier::with_assignments` in Rust, `Verifier` in Python, `createVerifier` in JavaScript and `--assignments` in the CLI. The development playground calls this rule **Named values**. [Recorded CLI examples](../examples/assignments.cast) · [Mathematical contract](../docs/semantics.md#named-scalar-assignments-on-the-v02-development-branch)

~~~python
from verimath import Verifier

grade = Verifier(assignments="p,q", completion=True)
assert grade.verify("p=1,q=0", r"Final: \boxed{q=0,p=1}.").equivalent is True
assert grade.verify("p=1,q=0", "q=1,p=0").equivalent is False
assert grade.verify("p=1,q=0", "p=1").equivalent is None
~~~

## Independent controls

Sixteen two-equation linear systems each have a unique rational solution. The benchmark derives the reference by inverting the coefficient matrix. It independently labels candidate values by substituting them into both original equations. Reordering variables, perturbing one value by 1/101, and omitting a field produced 16 correct acceptances, 16 correct rejections and 16 expected abstentions. A separate shared corpus exercises invalid values, duplicate names, radical arithmetic, Greek field names and ambiguous completions. [Generator and oracle](assignments.py) · [Shared labelled cases](../examples/assignments.jsonl)

At development commit `9c99c94`, the 48 short plain records ran in strict mode on one Windows x86-64 machine with Python 3.12.16 at 166,638 pairs/s, with 5.3 µs median and 7.0 µs p95 per pair. One worker parsed both operands for each call with the reference cache disabled. Timing used one warm-up followed by 20 measured sweeps. The benchmark measures grading a supplied solution record. It supplies its own solution keys. [Machine-readable measurements](assignments-results.json)

## What the development questions require

In the first 1,024 questions of OpenR1 development shard 0, 15 keys contained two or more equals signs and a comma or semicolon. Row 127 lists alternative solutions, row 300 requests the angles of a triangle without naming them, and row 883 numbers the roots of an equation. Field order is immaterial for a declared record, but assigning arbitrary names to an unordered set of roots would impose an extra condition.

We supplied field declarations for two reviewed questions and passed their original keys and all four generated solutions through the completion grader. Row 564 explicitly asks for coefficients `a,b,c`. Multiplying `(x+1)(x³−2x²−5x+6)` gives `x⁴−x³−7x²+x+6`. The stored key omits the names on two coefficients, so both grades identify a reference problem. The separately labelled coefficient fixture uses an independently reconstructed key.

Row 582 asks for the real parameters `p,q` in an identity. With `t=2^x`, the equation becomes `2^q * t^p = p*t + q` for every positive `t`. Two differentiations force `p=0` or `p=1`. The first would require `2^q = q`, which has no real solution. For positive `q`, taking `n=⌊q⌋` gives `2^q ≥ 2^n ≥ n+1 > q`, and for nonpositive `q` the left side is positive. The second case gives `q=0`. At development commit `9c99c94` the extractor abstained on both separately boxed submissions. All four responses went to review with their original keys. [Shard provenance and original-response results](assignments-results.json)

## Separately boxed values

The development grader can now read `Thus, the real numbers are \(p=\boxed{1}\) and \(q=\boxed{0}\).` when the question declares `assignments="p,q"`. Swapping the labels changes the verdict. A list of two boxes without an explicit assignment beside each value goes to review. [CLI recording](../examples/boxed-assignments.cast)

| Development question | With the original answer key | With an independently derived key |
| --- | --- | --- |
| 564, polynomial coefficients | Both responses went to review because the key omits two field names. | Both matched `a=-7,b=1,c=6`. |
| 582, parameters of an identity | One response matched. The other gave two boxes without directly assigning either value to a name and went to review. | The original key already matched the derived solution. |

Across these four selected responses, the number of decisions with the original keys rose from zero to one. The two results with a reconstructed key are a separate experiment. These examples were selected during development and cannot estimate dataset-wide accuracy or coverage. The report includes hashes of all four original generations. [Boxed-assignment results](boxed-assignments-results.json)

Both spellings were checked against the same substitution oracle in completion mode. Each produced 16 correct acceptances, 16 correct rejections and 16 expected abstentions. On the recorded Windows machine, median and p95 latency were 5.6 and 7.2 µs for plain records, and 6.1 and 7.7 µs for individually boxed records. Each timing comprises 20 sweeps of the 48 short inputs after one warm-up, with one worker and the reference cache disabled. The times exclude reading the dataset. [Timing and machine details](boxed-assignments-results.json)

## Reproduce

Build the development checkout in release mode. Install `pyarrow==26.0.1` for the sample and obtain the pinned first shard. [Dataset instructions](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m verimath check-labels examples/assignments.jsonl
python benchmarks/assignments.py data/openr1/all/train-00000-of-00020.parquet --output boxed-assignments-results.json
~~~
