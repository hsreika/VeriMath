# Checking a complete review of labelled choices

The v0.2 development build can read a response that judges every supplied option and concludes that one boxed letter is correct. Each label needs its own unconditional judgment. A second affirmative, a missing judgment or a conflicting selection sends the response to review. The final statement must explicitly select the correct option, operation or proposition. Extracting a letter does not establish that the reasoning used to select it is valid. [Shared fixtures](../examples/choice-conclusions.jsonl) · [CLI recording](../examples/option-reviews.cast)

## Development replay

Decisions increased from 218,732 to **218,750 out of 440,433**. All 18 changes were abstentions that became matches. They cover 16 distinct prompts. Every previous decision and every other status was preserved. The same protocol supplied the original reference, complete response and existing choice alphabet. The held-out partition remains reserved for the frozen replay. [Transition counts and hashes](option-review-development.json)

A separate Python reader checked the 72 individual judgments and the box against the key. For each judgment it reversed the polarity and, separately, removed the judgment from the original generation. All 144 altered responses abstained. A different reference label produced a rejection in all 18 originals. An injected conflicting selection produced 18 abstentions. [Independent audit](option_review_audit.py) · [Audit results](option-review-audit.json)

## Checks against the source questions

The first column identifies the normalized prompt by its SHA-256 prefix. Each calculation checks the selected option independently of the stored label. Two source qualifications are recorded in the table.

| Prompt | Choice | Mathematical check |
|---|---|---|
| `10dc399c1533` | C | For positive x, both x and (2ˣ−1)/(2ˣ+1) are positive and strictly increasing. Their product is strictly increasing. |
| `d69143e36021` | B | The middle two of eight sorted observations are 5 and 6. Their median is 5.5. |
| `a5ac2fca24e7` | C | For even f and g, max(f(−x), g(−x)) equals max(f(x), g(x)) at every x. |
| `cad648ff3872` | D | The principal square root of 121 is 11, so the two signed roots are ±11. |
| `05ca8e2472f8` | C | Both monomials have exponents 2, 4 and 1 on a, b and c respectively. |
| `cdb6c93f3ea0` | B | Zero is outside the positive natural numbers. |
| `2e39d0f1cf23` | D | Expanding (x+y)(x−y) gives x²−y². |
| `d2f2f197c818` | C | For every real x, 0 < x²+1 < x²+2. Taking reciprocals reverses the order. |
| `52e5d47797dd` | A | Expanding (x−2)² gives x²−4x+4. Distractor B has an unclosed exponent in the source. |
| `a205bc43e520` | B | Writing aˣ as exp(x ln a) gives derivative aˣ ln a. The question leaves the conventional real base condition a > 0 implicit. |
| `516b8704d573` | D | Dividing 5 by −1/2 gives −10. |
| `c3afce1e836c` | B | The squared modulus of 1−2i is 1²+(−2)² = 5. |
| `a10eda4992f0` | B | The total degree of x²y³ is 2+3 = 5. |
| `eafc330b1cfe` | C | The sum of the first n terms is 2ⁿ−1, below the next term 2ⁿ. |
| `63d54c5b36cf` | C | Zero is its own additive inverse. |
| `bd8d1cd5f08f` | C | Cubing 2b² gives 8b⁶. |

## Timing and reproduction

On 32 generated arithmetic reviews with independently shuffled options, VeriMath accepted all 16 correct selections and rejected all 16 incorrect selections. The previous build abstained on all 32. Math-Verify 0.9.0 with string extraction recorded 16 correct verdicts, 3 false accepts and 13 false rejects. Candidate median and p95 latency were 4.0 and 6.5 µs. This workload measures a particular response format on one Windows machine. [Outcomes, timing and memory](option-review-timing.json) · [Arithmetic workload](choice_conclusion_timing.py)

On a separate sample of 256 complete development responses, the two builds produced identical verdicts. Across four interleaved processes per build, throughput moved from 55,072 to 50,723 pairs/s and p95 latency from 32.5 to 35.7 µs. A second interleaved run gave 54,365 versus 56,065 pairs/s and p95 of 31.55 versus 33.7 µs. Throughput varied in direction, while the candidate had higher p95 in both runs. A same-build control gave 53,403 versus 53,488 pairs/s. Peak process memory was about 34.6 MiB for both builds. [Per-process timings](option-review-context-timing.json) · [Full-response workload](choice_context_timing.py)

Build the previous wheel from `5816dda70e5dc70481675bf334e31d713d078e1f` and the candidate with `maturin build --release --locked`. Install the wheels in separate environments with PyArrow 26.0.1 and psutil 7.2.2. Install Math-Verify 0.9.0 in the candidate environment for the focused comparison. The first replay verifies the digests of all 20 shards. For the repeat, run the full-response timing command a second time. For the same-build control, pass the candidate interpreter as OLD_PYTHON. Keep the file of complete changed responses local. [Pinned dataset](openr1-v010-shards.json)

~~~sh
python -m verimath check-labels examples/choice-conclusions.jsonl
python benchmarks/choice_conclusions.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/option_review_audit.py LOCAL_CHANGES.jsonl development.json --output audit.json
python benchmarks/choice_conclusion_timing.py --framing review --previous-python OLD_PYTHON --output timing.json
python benchmarks/choice_context_timing.py DATA --previous-python OLD_PYTHON --output context-timing.json
~~~

## Selecting the incorrect statement

When the final selection explicitly asks for the false or incorrect statement, the complete review must contain exactly one negative judgment. The boxed label must name that statement. A generic reference to an incorrect answer, an intermediate false claim or a count of false statements cannot select an option. On the complete development replay, this added three matches and preserved every prior status, bringing decisions to **218,753 of 440,433**. The independent reader checked all 12 judgments. All 24 individual removals and polarity reversals abstained. [Replay](negative-choice-development.json) · [Audit](negative-choice-audit.json)

Three counterexamples establish the false statements directly from the questions.

| Prompt | Choice | Counterexample |
|---|---|---|
| `95c30819e3fc` | C | For f(x) = x³+x², f(1) = 2 and f(−1) = 0. An odd function would require f(−1) = −2. |
| `0a40fc42a7eb` | D | At x = y = 1, x²+y² equals 2 and (x+y)² equals 4. |
| `81718d76dd3c` | C | At a = b = 1, exp(ab) equals e and exp(a)exp(b) equals e². The log-base product in another option uses the usual admissible logarithm bases. |

On 32 generated negative-choice reviews the candidate correctly accepted 16 and rejected 16. The positive-review build abstained on all 32. Math-Verify 0.9.0 with string extraction returned 16 correct judgments, 3 false accepts and 13 false rejects. Candidate median and p95 latency were 3.7 and 6.1 µs. To reproduce, use `--framing negative-review` in the focused timing command and build the previous wheel from `8d16191`. [Focused timings](negative-choice-timing.json)

The integrated build also uses Rust’s string-pattern search to locate sentence punctuation while preserving the whitespace and Unicode rules. On the 256 complete development responses, comparisons against `5816dda` gave 59,618 versus 62,900 pairs/s in the first run and 56,064 versus 63,912 in the repeat. Candidate p95 was 29.05 and 28.6 µs, respectively, against 30.1 and 31.3 µs. Both runs produced identical verdicts. Peak process memory stayed below 35 MiB in the median process measurements. These figures describe this sample and machine. [Both runs and per-process results](negative-choice-context-timing.json)
