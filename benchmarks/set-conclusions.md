# Named finite-set conclusions

The v0.2 development verifier reads an explicit set-valued conclusion such as “The intersection \\(A \\cap B\\) is \\(\\boxed{\\{1,2\\}}\\).” The words and the infix operator must agree. The expression must consist of two uppercase, single-letter operands. The result uses the existing exact finite-set comparison. A scalar, a bare comma list or an ambiguous singleton still goes to review. [Labelled examples](../examples/listed-sets.jsonl) · [CLI recording](../examples/set-conclusions.cast)

If the student states a concrete result and then boxes a different set, the response requires review. When a generic final answer repeats the same set, the engine can corroborate it by parsing both lists, including reordered or duplicate members. Both parses share the token and work budgets. Incomplete expressions, competing declarations, conditional conclusions and earlier results whose members the grader cannot establish also require review. [Set semantics](listed-sets.md) · [Resource and diagnostic tests](../tests/test_finite_set_operations.py)

## Development coverage and source checks

The complete development replay moved **13 responses from review to equivalent and eight from equivalent to review**. The net gain is five decisions, bringing the development total to 218,775 of 440,433. No response switched between equivalent and different. The evaluation used the original keys, completions and choice metadata and left the held-out partition sealed. [Counts, native hashes and changed-record digest](set-conclusions-development.json)

The independent reader checked the exact boxed membership for all 21 changed responses across 19 distinct questions. Each source question also received its own mathematical check. For example, intersecting the nonnegative integer solutions of $\\sqrt{x}\\leq 4$ with $|x|\\leq 2$ gives the set containing 0, 1 and 2. In another problem, the base-two logarithm constraint $0<\\log_2(x+1)<2$ gives $1<x+1<4$, so the integers shared with the stated finite set are 1 and 2. The audit also tests all new acceptances with a contradictory prior set and a conditional statement. [Source computations and extraction checks](set_conclusions.py)

All eight withdrawals contained an earlier set-result declaration in prose. Their terminal sets matched the keys. Seven solve the printed problems, but the grader could not establish agreement between both declarations. The eighth problem calls $A=\\{0,1,2\\}$ the universal set while assigning $-1$ to $B$. Ordinary union of the two printed lists matches the key. The universal-set premise is inconsistent. These eight review verdicts are counted against decision coverage. The former seven illustrate the cost of the stricter extraction rule.

## Focused checks and performance

A deterministic workload contains 120 short completions. Python set operations label 48 correct records, 24 incorrect records and 48 responses requiring review. The preceding development build gave credit to all 24 deliberately conflicting declarations. The new build returned the expected verdict for every row. This is a regression workload constructed to exercise the change. Its false-acceptance count cannot estimate the prevalence of this error on OpenR1.

| Build | Accept / reject / review | Pairs/s | Median µs | p95 µs | Peak process MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Preceding development build | 48 / 0 / 72 | 124,805 | 7.0 | 13.8 | 41.54 |
| Development build with the change | 48 / 24 / 48 | 140,318 | 6.2 | 11.4 | 41.57 |

Each build ran one warm-up and 31 sweeps on a single Windows machine with Python 3.12.16, one worker and the reference cache disabled. The release-mode build keeps the set checks outside the common scalar path and avoids constructing a denominator for integer literals. For 32 ordinary polynomial controls, six alternating pairs of processes each ran 1,201 measured sweeps. Median throughput was 118,235 pairs/s before and 119,359 after. The individual paired throughput ratios ranged from 0.960 to 1.042. [Timings, workload hash and all scalar runs](set-conclusions-timing.json)

## Reproduce

Build the candidate and the preceding development commit `a3139f5` in separate release-mode Python environments. Supply the preceding interpreter as `$PREVIOUS_PYTHON`. Use the pinned research dependencies and twenty original shards from the [baseline](stable.md#openr1-all-questions-and-generations). The full generation review file is local research output.

~~~sh
python -m verimath check-labels examples/listed-sets.jsonl
python -m pytest tests/test_finite_set_operations.py
python benchmarks/set_conclusions.py DATA --previous-python "$PREVIOUS_PYTHON" --review local-changes.jsonl --output development.json
python benchmarks/set_conclusions.py DATA --previous-python "$PREVIOUS_PYTHON" --timing --output timing.json
~~~
