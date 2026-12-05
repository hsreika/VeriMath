# Named tuples and rational linear systems

The v0.2 development verifier can check a solved assignment against a reference system with a unique rational solution. A submitted record must bind a value to each declared field. Copying the equations, omitting a field, or supplying a singular or inconsistent reference gives a review verdict. [Shared labelled examples](../examples/named-systems.jsonl) · [CLI recording](../examples/named-systems.cast)

~~~python
from verimath import Verifier

grade = Verifier(assignments="x,y")
key = "x+y=5; x-y=1"
assert grade.verify(key, "(y,x)=(2,3)").equivalent is True
assert grade.verify(key, "x=2, y=3").equivalent is False
assert grade.verify(key, key).equivalent is None
assert grade.verify("x+y=5; 2x+2y=10", "x=3,y=2").equivalent is None
~~~

Semicolon-separated equations and TeX `cases` may use rational coefficients and redundant consistent rows. The engine performs bounded exact row reduction, checks consistency of every row and requires a pivot for every unknown. The limit is eight declared unknowns and sixteen equations, subject to the caller's work, token and coefficient limits. Nonlinear relations and variable denominators require review. [Implementation](../src/parser/linear_system.rs) · [Public grading contract](../docs/semantics.md)

## What changed on OpenR1

The automatic rule can compare explicit named tuples when the key and response both supply the same ordered names. For instance, a response can introduce its terminal tuple with “The ordered pair \\((x,y)\\) is”. A bare tuple supplies no field names. An ambiguous heading or competing answer requires review. The original OpenR1 protocol supplies no assignment schema, so the opt-in linear-system feature contributes no decisions to this count.

The replay of all 440,433 development generations preserved every earlier definitive verdict and added three equivalent verdicts. The resulting totals are 214,040 equivalent and 4,730 different. Of the remaining abstentions, 223 changed diagnostic category. The held-out partition remains reserved for the freeze. [Native hashes, counts and review digest](named-systems-development.json)

| Original problem | Independent check of its answer |
| --- | --- |
| Two-digit numbers whose concatenation and second expression are squares | Exhausting all 8,100 ordered pairs gives only (17,64). The expressions are 1,764 and 3,481. |
| Parameters describing the real root of a cubic via an inverse function | The irreducible monic cubic forces q p² = 3/2 and q p³ = 7/2. This gives p = 7/3 and q = 27/98. For positive q the inverse lies in (0,1) on the specified domain. |
| Distinct integer roots of a monic quadratic with prime coefficients | Both roots are negative and their product is prime q. The roots must be −1 and −q, so p = q + 1 forces (p,q) = (3,2). |

The replay independently reads the names and exact values in the original reference and terminal answer. It checks each against its problem solution. Altering the reference names or introducing an earlier conflicting answer or restriction requires review. [Independent checks and workload generator](named_systems.py)

## Focused solver benchmark

On one Windows 11 system with CPython 3.12.16, 24 generated nonsingular two-by-two systems each had one correct solved record, one incorrect record and one copy of the unsolved equations. Cramer's rule generated the expected values. Both development VeriMath and a restricted SymPy 1.14.0 adapter using `linsolve` accepted 24, rejected 24 and abstained on all 24 copies. The preceding build abstained on all 72. In a separate 144-case comparison of one to eight unknowns, the verifier agreed with independent coefficient and augmented-matrix rank checks and direct substitution.

| Engine on 72 short inputs | Pairs/s | Median µs | p95 µs | Peak process MiB |
| --- | ---: | ---: | ---: | ---: |
| Development VeriMath | 53,270 | 16.9 | 26.9 | 29.13 |
| SymPy with workload-specific input adapter | 904 | 1,061.1 | 1,985.9 | 64.77 |

Measurements use one warm-up and 21 timed sweeps in separate Python processes. VeriMath uses one worker and a disabled reference cache. On 32 ordinary scalar controls all verdicts were preserved and median throughput across four interleaved processes was 111,236 pairs/s before and 111,869 after. These timings describe the generated workload on this machine. [Timing, versions and control runs](named-systems-timing.json)

## Reproduce

Build this checkout in release mode and install the preceding development build at `7d5575de4576f21f602fd77dd216fb094cd5de2a` in a separate Python environment. Supply its interpreter as `$PREVIOUS_PYTHON`. The independent reader uses SymPy 1.14.0 and Lark 1.2.2. The replay uses PyArrow 26.0.1, the pinned twenty shards and the existing development partition. [Dataset and setup](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m verimath check-labels examples/named-systems.jsonl
python -m pytest tests/test_named_systems.py
python benchmarks/named_systems.py data/openr1/all --previous-python "$PREVIOUS_PYTHON" --review local-changes.jsonl --output development.json
python benchmarks/named_systems.py data/openr1/all --previous-python "$PREVIOUS_PYTHON" --timing --output timing.json
~~~
