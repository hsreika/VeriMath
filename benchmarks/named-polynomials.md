# Named polynomial identities and complete linear factors

The v0.2 development engine can certify `(n+1)^2 = n^2+2n+1` under automatic grading. Each operand independently supplies the same scalar symbol, rational polynomial arithmetic and a nonlinear result. Equality follows from comparing every coefficient. Different polynomials can agree at particular parameter values, so a mismatch under this implicit interpretation needs review. Variable denominators, ambiguous function applications and optional specializations also need review. [Labeled examples](../examples/named-polynomials.jsonl) · [Recorded CLI session](../examples/named-polynomials.cast)

For a task that specifically asks for linear factors, declare `answer_type="linear_factorization"` and optionally `variable="n"`. The reference may be an expanded integer polynomial of degree at least two. The submission must show a product of primitive integer linear factors, with optional nonzero integer content and positive integer multiplicities. Each factor's integer coefficients have greatest common divisor one. For `2x^2-2` the engine accepts `2(x+1)(x-1)`, rejects the different product `2(x+2)(x-1)` and requests review for `(2x+2)(x-1)` or the expanded key. Factorization over arbitrary extensions and unsplit irreducible higher-degree factors are outside this rubric. Prepared operands retain their submitted form. [Semantics](../docs/semantics.md#declaring-the-answer-type) · [Generated contract checks](../tests/test_named_polynomials.py)

## Original-protocol development replay

Compared with `c48708c8` on the same 440,433 responses, definitive decisions increased from 218,763 to **218,767**. The new decisions are four matches across three prompts. All 4,730 previous rejections and 214,033 previous acceptances held. Other transitions occurred between review statuses, including 22 newly identified resource limits. The OpenR1 grader used its original metadata throughout. The opt-in factorization rubric has no effect on this count. [Transition matrix, binary hashes and review fingerprint](named-polynomials-development.json) · [Independent verifier](named_polynomials.py)

| Source prompt hash prefix | Generations | Independent source check |
|---|---:|---|
| `9977605d5c976168` | 2 | The task asks to factor a²−5a−6. The integer roots are 6 and −1. Both submissions give (a+1)(a−6). |
| `c90202997460ff82` | 1 | The task asks to factor a²−81. The difference of squares gives (a−9)(a+9). |
| `44c1899f54568807` | 1 | The task asks for 3a times −2a. Multiplication gives −6a² for every a. |

The audit reads the operation and operand from each source question and compares them with the key, the operand named in the response and the boxed answer using Lark and exact SymPy polynomials over the rationals. For a factorization request, it separately checks the submitted factors and contents. Perturbing the source expression in the completion, changing the reference's coefficient or symbol, inserting a conflicting declaration, imposing a restriction or introducing a removable pole all trigger review.

A screen of the full development partition found **1,490 still-abstaining responses on 603 prompts** with independently matching named-polynomial keys and terminal boxes. Another 655 responses on 575 prompts had small integers in both positions. Of those, 599 matched and 56 differed. The leading integer diagnostics were competing final declarations (266), a qualified or rejected box (115) and a box used as an operand (98). A final numeral or a polynomial identity alone cannot resolve those diagnostics. These counts describe opportunities to study. [Screen and locator fingerprint](polynomial-gap-development.json) · [Screening method and bounds](polynomial_gap_screen.py)

## Timing

On 32 equal named-polynomial identities, both this build and Math-Verify 0.9.0 accepted all 32. The previous build abstained on all 32. The new build measured 7.9 µs median, 8.7 µs p95 and 28.59 MiB peak process memory. Math-Verify measured 14.22 ms median and 18.76 ms p95. This positive-only workload measures identity coverage and latency. It cannot estimate false acceptance.

The separately configured factorization workload contained 16 correct products, 16 wrong products and 16 expanded answers requiring review. All 48 had the expected outcome, with 12.0 µs median and 16.7 µs p95. On the 32 unchanged ordinary scalar controls the previous and development builds both graded every pair correctly. Median throughput over four interleaved process runs was 101,681 and 111,370 pairs/s respectively on this machine. [Latency, throughput, outcomes and process memory](named-polynomials-timing.json)

## Reproduce

Use the pinned shards and research dependencies from the [OpenR1 baseline](stable.md), including SymPy 1.14.0, Lark 1.2.2 and Math-Verify 0.9.0. Install the release-mode wheel for commit `c48708c8` in a separate environment with PyArrow 26.0.1 and psutil 7.2.2. Install the candidate wheel into the active research environment. Keep raw dataset records in local storage.

```sh
python benchmarks/named_polynomials.py DATA --previous-python PREVIOUS_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/polynomial_gap_screen.py DATA --output screen.json
python benchmarks/named_polynomials.py DATA --previous-python PREVIOUS_PYTHON --timing --output timing.json
python -m verimath check-labels examples/named-polynomials.jsonl
```
