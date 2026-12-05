# Named polynomial function definitions

The development build compares rules such as $f(x)=(x-2)^2$ and $f(t)=t^2-4t+4$. A bound parameter may be renamed on either side. The function name must match. The ordinary polynomial parser checks the body using exact rational coefficients and the existing degree, coefficient, work, input, token and depth limits. Both operands must state a complete definition. [Labelled examples](../examples/polynomial-definitions.jsonl) · [Recorded CLI session](../examples/polynomial-definitions.cast)

The verifier accepts single-argument definitions named f, g or h with an ordinary lowercase parameter other than e, i, f, g or h. Powers in a rule must have positive integer exponents. Variable denominators, qualifications, recursive calls and free parameters require review. Equal coefficients establish agreement at every input. A nonzero constant difference establishes disagreement everywhere. Other differences require more information about the question’s input domain. For example, $t$ and $t^2$ agree on the domain $\{0,1\}$.

## Development coverage

**Zero net decisions** across 440,433 development generations. Both builds decided 218,556. All prior definitive verdicts were preserved. The candidate changed the diagnostic on 1,560 abstentions. The complete replay used the existing dataset revision, partition and grading inputs. [Counts and binary hashes](polynomial-definitions-development.json) · [Replay program](polynomial_definitions.py)

Matching polynomial bodies can give a misleading estimate of coverage. One sampled response gives $f(n)=n-1$ for $n\geq2$ and separately gives $f(1)=1$. Its final box contains only $f(n)=n-1$. At $n=1$ that formula gives 0. The hidden reasoning block is handled by the existing protocol. Visible prose outside a supported result heading keeps these function definitions in review. The narrower rule is available for direct API and CLI grading.

## Focused benchmark

The workload contains 16 identities checked with SymPy over the rationals and 16 submissions shifted by one. Each child process runs a warm-up and five timed sweeps. The verifier uses one worker with its reference cache disabled. Math-Verify 0.9.0 receives the same rules as TeX using the existing benchmark harness. [Timings, memory and outcomes](polynomial-definitions-timing.json) · [Benchmark harness](trig.py)

| Engine on named rules | Correct | Incorrect | Abstentions | Median | p95 |
|---|---:|---:|---:|---:|---:|
| Prior development build | 0 | 0 | 32 | 0.4 µs | 0.4 µs |
| Development build with named rules | 32 | 0 | 0 | 7.0 µs | 7.6 µs |
| Math-Verify 0.9.0 | 16 | 16 false rejections | 0 | 90.5 ms | 123.6 ms |

On the separate 32 existing polynomial controls both builds graded every pair correctly. Median times were 7.15 and 7.30 µs. This short local run measures these examples only.

Install the previous build from commit 118419f and the candidate in separate Python environments. Use the pinned research dependencies and local dataset directory described in the [baseline](stable.md). Run from the repository root with the candidate interpreter.

```sh
python benchmarks/polynomial_definitions.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/polynomial_definitions.py DATA --previous-python OLD_PYTHON --timing --output timings.json
```
