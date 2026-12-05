# Affine Cartesian line equations

The development build compares complete equations of the form $y=mx+b$ in the ordinary x rubric. It expands rational arithmetic exactly, so $y=2(x-3)$ agrees with $y=2x-6$. Equal slopes with unequal intercepts establish disagreement at every x. Two lines with different slopes can coincide on the input specified by a question, so automatic grading leaves that case in review. A scalar, a named function definition or a vertical-line equation cannot substitute for the declared output y. [32 labelled cases](../examples/cartesian-lines.jsonl) · [Recorded CLI session](../examples/cartesian-lines.cast)

The polynomial body must simplify to degree at most one using the existing work, degree, coefficient, syntax and time limits. A denominator depending on x stays in review even when a factor could cancel. A submission can state the equation on its own or give a complete line heading after a derivation. A segment or ray, an attached restriction, an earlier competing equation or an additional part can invalidate that extraction.

## OpenR1 development results

The preceding build decided 218,565 of 440,433 generations. This build decided **218,582**, gaining 17 matches across 14 distinct prompts. Every prior definitive verdict remained the same. The other 636 status changes remained undecided. The replay used the original references, generations and choice rubrics. [Transition counts, split revision and binary hashes](cartesian-lines-development.json)

For each of the 17 new decisions, a separate Python reader decoded the boxed equation, expanded both sides using SymPy, and checked slope and intercept. An independent question-level check re-derived the tangent lines from the original curves and the specified points. One question instead asked for a parallel line through $(1,1)$. The reference and submission agreed with the independently derived line in all 17 cases. The checks also covered a parallel line shifted by one, a mixed-type key and a restricted submission for each changed response. [Source transcriptions, exact derivatives and replay](cartesian_lines.py)

For example, the derivative of $x^3+x+1$ at 1 is 4. Through $(1,3)$ the line is $y=4x-1$. Another prompt defines $f(x)=x^3+2f'(1)x^2$. Writing $a=f'(1)$ gives $a=3+4a$, hence $a=-1$. Since $f(1)=-1$, its tangent is $y=-x$.

## Focused benchmark

A local workload used 16 pairs of equivalent lines and 16 parallel shifts. VeriMath and Math-Verify 0.9.0 each graded all 32 correctly. The previous VeriMath build abstained on all 32. The candidate median was 4.9 µs and p95 was 5.2 µs. Math-Verify’s median was 33.1 ms and p95 was 51.6 ms under the existing TeX harness. On 32 unchanged scalar polynomial controls, both VeriMath builds recorded a 4.8 µs median and 5.2 µs p95. Each process ran one warm-up and five measured sweeps. [Counts, timings and memory](cartesian-lines-timing.json)

Install the preceding development build from 944e601 and the candidate in separate environments. Use the dataset and research dependencies from the [baseline](stable.md). Run with the candidate interpreter from the repository root.

```sh
python benchmarks/cartesian_lines.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/cartesian_lines.py DATA --previous-python OLD_PYTHON --timing --output timings.json
```
