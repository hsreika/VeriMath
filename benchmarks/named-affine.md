# Two-term named affine identities

On the v0.2 development branch, the ordinary math grader can certify that `4n-4` and `-4+4n` have identical coefficients. Both expressions must contain one nonzero integer constant and one nonzero integer multiple of the same lowercase parameter. Either term may come first. The explicit variable rubric supports more general polynomials and non-equivalence checks. [Labelled examples](../examples/named-affine.jsonl) · [Recorded CLI session](../examples/named-affine.cast)

The engine reads each operand independently. Different symbols, unequal coefficients, a bare symbol, a product without an intercept, and an undeclared denominator cannot establish this identity. In completion mode a boxed expression may follow an explicit answer, simplification or sequence-term heading. A competing result, a conditional answer or evidence of division in the visible derivation requires review. For example, cancelling $(a-2)$ from $(a-2)(a^2-4)/(a-2)^2$ leaves the excluded point $a=2$. The source key and submitted box can both say $a+2$ without reporting that point.

## Development replay

The development split contains 440,433 generations. Decisions increased from 218,593 to **218,596**, including three additional matches. All earlier decisions were preserved. Another 939 abstentions acquired a different diagnostic. The held-out partition remains reserved for a frozen run. [Transition counts and binary hashes](named-affine-development.json) · [Replay and independent reader](named_affine.py)

For each new decision a separate parser built an exact integer polynomial in SymPy. The reader checked that both operands named the same symbol and had degree one, then compared their values at zero and one. Two distinct evaluations determine an affine polynomial. Each response was also checked against an altered intercept, a renamed symbol, a competing final answer and a conditional introduction.

All three source questions admit independent derivations. The prefixes identify the normalized development prompts.

| Prompt | Independent result |
|---|---|
| c38070941064c497 | Since $k\,k!=(k+1)!-k!$, summing from 1 through 1580 gives $1581!-1=1581a-1$ for $a=1580!$. |
| 7001694e5dfa6475 | Expanding $(1+a)(1-a)+a(a-2)$ gives $1-a^2+a^2-2a=1-2a$. |
| 856806e5d0ed6ea9 | Expanding $(a+4)(a-4)-(a-1)^2$ gives $a^2-16-a^2+2a-1=2a-17$. |

## Focused timing

The 32 generated named identities use four parameter names, signed nonzero intercepts and term reordering. Both operands are parsed on each comparison. The separate 32 existing scalar controls contain 16 equivalent and 16 unequal pairs. Times below are median and p95 per pair from five warm runs on the same Windows host. All named pairs are equivalent, so that workload cannot measure false acceptance. The labelled fixtures independently exercise review and rejection. [Raw outcomes, throughput and memory](named-affine-timing.json)

| Grader | Named identities | Median / p95 | Scalar controls | Median / p95 |
|---|---:|---:|---:|---:|
| Previous development | 32 reviews | 0.5 / 0.5 µs | 32 correct | 7.1 / 7.6 µs |
| Named affine support | 32 correct | 4.5 / 4.8 µs | 32 correct | 7.1 / 7.5 µs |
| Math-Verify 0.9.0 | 32 correct | 2,068.3 / 2,461.3 µs | — | — |

Use separate Python environments for the preceding commit 59954d3 and this change. Follow the [pinned dataset and dependency instructions](stable.md) and build each wheel with maturin in release mode. The review file contains full development generations and belongs outside Git.

~~~sh
python -m verimath check-labels examples/named-affine.jsonl
python -m pytest -q tests/test_named_affine.py
python benchmarks/named_affine.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/named_affine.py DATA --previous-python OLD_PYTHON --timing --output timing.json
~~~
