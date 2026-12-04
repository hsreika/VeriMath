# Finite sets of ordered solutions

On `development/v0.2`, use `tuple_set` for questions such as “find every integer pair `(x,y)`.” Each solution has ordered coordinates. The list of solutions can appear in any order. This is also how SymPy represents finite solutions to multivariable systems. [Mathematical contract](../docs/semantics.md#finite-sets-of-ordered-solutions) · [SymPy solver documentation](https://docs.sympy.org/latest/modules/solvers/solveset.html)

~~~python
from verimath import Verifier

key = Verifier(answer_type="tuple_set", completion=True).prepare("{(1,2),(3,4)}")
assert key.verify(r"Final answer: \boxed{(3,4)}, \boxed{(1,2)}.").equivalent is True
assert key.verify("Final answer: (3,4).").equivalent is False
assert key.verify("Final answer: (1,2) or (3,4).").equivalent is None
~~~

Use the rubric when the question establishes the meaning of the list. Applications that accept any one solution need different grading. The rule also cannot grade a triangle up to permutation of its sides or a family with a free parameter. [31 labeled CLI examples](../examples/tuple-sets.jsonl) · [Recorded CLI session](../examples/tuple-sets.cast)

## Development sample

We screened the first 1,024 reference answers from shard zero of the pinned OpenR1 training data for at least two parenthesized fragments containing a comma or semicolon. This found 18 questions. Reading the questions identified nine that asked for a finite set of ordered solutions. We graded both original generations for each. The previous default graded 0 of 18 responses. The new, question-supplied rubric graded 5 of 18. All five accepted responses also solved their source equation under an independent check. This selected sample measures coverage with extra information supplied to the grader. [Exact selection, inputs and verdicts](tuple-sets-results.json) · [Replay code](tuple_sets.py)

| Shard-zero row | Accepted / available | Independent check or reason for review |
|---|---:|---|
| 18 | 0/2 | The completions use introductions outside the supported extraction rules. The equation can be checked by enumerating triples in the stated range 1 to 10. |
| 265 | 1/2 | Rearranging gives (x+3)(y−x−3)=3. Its four signed divisors give exactly four ordered pairs. |
| 459 | 2/2 | (x−y)(x+y)=7. Enumerating the four signed choices for x−y and solving each linear pair gives the complete set. |
| 490, 674, 837 | 0/6 | The reference uses a tuple assignment, adjacent pairs without a separator, or semicolons inside coordinates. |
| 679 | 1/2 | The quartic composition forces a monic quadratic P(x)=x²−4x+e. Its constant term requires e²−3e=40. Substituting 8 and −5 gives (28,−48) and (2,56). |
| 870 | 1/2 | Let s=x+y. Then z=12−s and s²+30+(12−s)²=230, giving s=14 or −2. For each s, the roots of t²−st−15 give both ordered choices for x and y. |
| 1002 | 0/2 | The reference begins with an incomplete coordinate assignment. Both grades report a reference-side problem. |

For each decision, the independent reader extracted all visible integer tuple boxes after the reasoning block. It compared those values and the reference with solutions derived from the question. The nine excluded questions involved infinite families (73, 774), equivalent unordered objects (211, 443, 902), interval or parameter-range answers (461, 562, 1011), and a question asking for primes (972). The held-out shard and full replay are reserved for a milestone evaluation.

## Focused benchmark

The workload has 16 matching and 16 different pairs. Reordering tuples, adding duplicates, dropping a solution and swapping coordinates generate four cases per input. Python set equality supplies independent labels. Both engines received identical TeX. VeriMath used one worker with its reference cache disabled. Math-Verify 0.9.0 used its LaTeX parser with text fallback disabled. One warm-up and five timed sweeps ran per engine in a separate process. Timings include parsing both operands, and memory is peak process RSS. [Raw results and environment](tuple-sets-results.json) · [Timing method](trig.py)

| Engine | Correct / 32 | False accepts | False rejects | Abstentions | Median / p95 | Pairs/s | Peak RSS |
|---|---:|---:|---:|---:|---:|---:|---:|
| VeriMath development | 32 | 0 | 0 | 0 | 6.2 / 8.1 µs | 144,993 | 27.89 MiB |
| Math-Verify 0.9.0 | 32 | 0 | 0 | 0 | 50.6 / 93.7 ms | 17.6 | 67.03 MiB |

These timings cover short two-coordinate integer pairs on one Windows machine. The engines use different parsing and comparison strategies. Application latency on full completions requires a separate measurement.

## Reproduce

Build this revision and the previous branch head `a058d300c9e861938e48489ba3b59adeb9effabd` in separate Python environments with `maturin develop --release --locked`. The development wheels retain the v0.1.1 version in their metadata. The report records their distinct binary hashes. The benchmark uses the Math-Verify, SymPy and psutil versions listed in the report. Install PyArrow for the optional replay and supply the first pinned Parquet shard. Omit both `--shard` and `--previous-python` for the synthetic comparison alone. [Dataset manifest](openr1-v010-shards.json)

~~~sh
cargo test --locked -p verimath --test contract tuple_set
python -m pytest -q tests/test_tuple_sets.py
python -m verimath check-labels examples/tuple-sets.jsonl
python benchmarks/tuple_sets.py --output tuple-sets-results.json --previous-python /path/to/previous/python --shard data/openr1/all/train-00000-of-00020.parquet
~~~
