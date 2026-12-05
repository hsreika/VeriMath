# Exact percentages with explicit units

Two marked percentages can be compared without a question-specific scale. For example, $12.5\%$ equals $(25/2)\%$. Automatic grading checks that each operand supplies its own percent mark or the word “percent.” A bare $0.125$, a bare $12.5$, a degree measure and a value reported in percentage points all require more information. The existing declared percent and ratio rubrics remain available for those questions. [33 labelled cases](../examples/marked-percentages.jsonl) · [Recorded CLI session](../examples/marked-percentages.cast)

The unit may appear inside or immediately outside the final box. A slash fraction needs a space before its label or parentheses around the magnitude. Group arithmetic before attaching a unit. The existing byte, work, bit, depth, time and token limits apply. A partial calculation, an approximate value or a competing interpretation in the visible response can trigger review.

## Development replay and source checks

The preceding build decided 218,582 of 440,433 development generations. This build decided **218,593**. The 11 new decisions were matches across nine distinct development questions. No prior definite verdict changed. Another 456 status changes remained undecided. An independent reader checked each marked magnitude exactly. All 11 passed controls with the submitted magnitude, a one-percentage-point shift and a bare key missing its scale. [Transitions and hashes](marked-percentages-development.json) · [Independent reader and replay](marked_percentages.py)

| Source question | Mathematical check |
|---|---|
| Profit, express revenue and lamp sales, hashes a03f5a567c73a7a4, ca9e3450ac3bb845 and 879f51ed74303042 | The two-period ratios are 4,320/3,000, 576/400 and 72,000/50,000. Each is 1.44. Its positive square root gives a 20% increase per period. |
| Production, donations and deliveries, hashes f95f7e2a99df0b78, 46622bf660e7130e and 1d56fbe49db719aa | The corresponding ratios are 24,200/20,000, 12,100/10,000 and 121,000/100,000. Each is 1.21, giving a 10% increase per period. |
| Additional work, hash 3b70a4df2c2438b8 | The original team rate is 125 items per hour. After six hours, 650 items remain including the new work. In four hours this needs 162.5 items per hour, an increase of 30%. |
| Stock ownership, hash 5dd3e70a7ac05969 | Let $a,b,c$ count investors holding only A, B or C and $d$ those holding B and C without A. The conditions give $b+c=a$, $b+d=2(c+d)$ and $3a-1+d=28$. Nonnegative integer counts force $a=8,c=1,b=7,d=5$. The requested proportion is 7/28 or 25%. |
| Contingency table, hash dcebb2f125f9dbd2 | The supplied statistic 4.073 falls between the 5% and 2.5% critical values. The textbook key reports the 95% threshold. The table does not establish a 95% posterior probability that the variables are related. |

A separate screened response explicitly discusses both 1% and 99% and calls its chosen interpretation likely. Selecting the last box would discard a material qualification. That response remains in review. The counts above measure agreement with the submitted reference under the pinned protocol.

## Performance

On a balanced local benchmark of 32 marked pairs, the candidate graded all 32 correctly. The previous build and Math-Verify 0.9.0 abstained on all 32 using the common TeX harness. The candidate median was 2.9 µs and p95 was 5.0 µs. The workload mixes written percent words with TeX marks, so it exercises both arithmetic and notation. [Complete timings, throughput and memory](marked-percentages-timing.json)

For unchanged arithmetic, four independent processes per build ran in balanced order. Each timed 4,608 comparisons after warm-up. Median throughput was 305,566 pairs/s on the previous build and 309,078 pairs/s on the candidate. The medians of the process p95 latencies were 3.2 and 3.1 µs respectively. This measures a small rational arithmetic workload on one machine.

Install the preceding development build at 636c7c5 and the candidate in separate environments. Use the pinned [dataset and research dependencies](stable.md) and run with the candidate interpreter.

```sh
python benchmarks/marked_percentages.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/marked_percentages.py DATA --previous-python OLD_PYTHON --timing --output timings.json
```
