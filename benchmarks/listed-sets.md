# Explicit finite sets in automatic grading

In the v0.2 development build, `\{1,2\}` and `\left\{2,1,2\right\}` are equal. Both expressions display a list of exact real constants between matched TeX set braces. Set comparison ignores membership order and duplicates. The empty forms `\{\}`, `\emptyset`, `\varnothing` and `∅` agree. These inputs use the existing finite-set evaluator and its 64-entry limit, including repeated entries. [Executable examples](../examples/listed-sets.jsonl) · [Recorded CLI comparisons](../examples/listed-sets.cast)

A single expression inside braces can denote a fractional part. Automatic grading sends it to review. A question that specifies a set can use `Verifier(answer_type="set")` for singleton sets, raw braces, set operations and finite filters. Both operands supply their own notation in automatic mode. A scalar, ordered tuple or raw comma list cannot supply the missing set type of the other operand. [Set operations and explicit rubrics](finite-set-operations.md)

In a completion, the submitted set can stand alone, occupy its own boxed display or follow an explicit complete-answer or set-result declaration. “The union of sets A and B is” reports a result. “One subset is” and “take the complement of” can introduce only part of the answer and trigger review. A competing visible record or qualified declaration can also trigger review. [Extraction contract](../docs/semantics.md)

The development branch also recognizes a named infix operation in the conclusion and checks a separately stated concrete result against the final set. [Syntax, changed verdicts and independent source checks](set-conclusions.md)

## Development results

The previous build graded 218,313 of 440,433 responses. The new build graded **218,556**. All 243 new verdicts were matches across 176 distinct normalized prompts. No previously definitive verdict changed. Another 754 abstentions changed diagnostic status and still require review. The evaluation used every original development generation and filtered shard 18 by the existing normalized prompt hashes. [Transitions, binary hashes and input revision](listed-sets-development.json)

An independent reader extracted each submission’s terminal box and used SymPy to evaluate the constants. It proved set inclusion in both directions for every new match. This checks equivalence to the reference separately from whether the original question supports that reference. [Independent verifier and replay](listed_sets.py)

| First five distinct changed prompts | Result from the source question |
|---|---|
| `1ad1cb4ba9c730a8` | The polynomial factors as (x−1)(x−2). Both roots are in the second set, so their intersection is {1,2}. |
| `ccf4735ef40f08f3` | The union of {2,5,6} and {3,5} contains exactly 2, 3, 5 and 6. |
| `c1077aaf41085c97` | The elements common to {1,2,5} and {1,3,5} are 1 and 5. |
| `86786feec2ff79d2` | The roots of (x−5)(x+1) are 5 and −1. The roots of x²−1 are ±1. Their union is {−1,1,5}. |
| `4a3905cb420f7068` | f(x)+f(−x)=1. The two centered terms lie in (−1/2,1/2) and are negatives of one another. The floors sum to 0 when x=0 and to −1 otherwise. |

## Performance

The 32 labeled set pairs include permutations, duplicates, missing members and extra members. Python sets of rational numbers provide the labels. The preceding build abstained on all 32. The development build and Math-Verify 0.9.0 each decided all 32 correctly. Each isolated worker warmed once, then ran five timed sweeps over both operands. [Raw latency, throughput and memory](listed-sets-timing.json) · [Timing method](trig.py)

| Engine | Median / p95 | Pairs/s | Peak process memory |
|---|---:|---:|---:|
| Previous development build | 0.4 / 0.5 µs | 1,553,398 | 27.43 MiB |
| New development build | 7.3 / 9.4 µs | 127,694 | 27.75 MiB |
| Math-Verify 0.9.0 | 13.96 / 24.15 ms | 67.3 | 66.70 MiB |

The previous build stopped at the first unsupported token. A separate 32-pair fraction and polynomial control gave 32 correct results on each VeriMath build, with p95 latency of 7.8 µs before and 7.5 µs after. These short runs describe performance on the measured host.

## Reproduce

Build `ee9f948` and the candidate separately with `maturin develop --release --locked`. Install PyArrow 26.0.1 and psutil 7.2.2 in both environments. The candidate uses SymPy 1.14.0, Lark 1.2.2, mpmath 1.3.0 and Math-Verify 0.9.0. The script writes changed prompts and completions to the local review path. [Pinned OpenR1 shards](openr1-v010-shards.json) · [Release coverage gate](v0.2.0.md)

~~~sh
python -m verimath check-labels examples/listed-sets.jsonl
python -m pytest -q tests/test_finite_set_operations.py tests/test_answer_types.py
python benchmarks/listed_sets.py data/openr1/all --previous-python /path/to/previous/python --review local-development-review.jsonl --output listed-sets-development.json
python benchmarks/listed_sets.py data/openr1/all --previous-python /path/to/previous/python --timing --output listed-sets-timing.json
~~~
