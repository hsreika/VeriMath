# Exact integer exponentials and an undeclared base

The v0.2 development verifier compares rational expressions in Euler’s number. For example, `(exp(2)-1)/(exp(1)-1)` and `exp(1)+1` agree. It reuses the bounded rational-function engine. A nonzero polynomial with rational coefficients cannot vanish at the transcendental number e. A zero denominator still sends an answer to review. The Unicode symbol ⅇ and integer-argument exp denote the same constant and its powers. The zeroth power of ⅇ and exp(0) both give 1. Other zeroth powers within exponential expressions stay in review, including 0⁰. [Shared examples](../examples/exponential-values.jsonl) · [CLI recording](../examples/exponential-values.cast) · [W3C mathematical entities](https://www.w3.org/2003/entities/2007/w3centities-f.ent)

For plain undeclared e, the automatic grader can prove a polynomial identity for every scalar base. Distinct polynomials can coincide at particular values, so their comparison stays in review. A bare letter, division by the unspecified base, a fractional exponential argument, and mixing a plain symbol with an explicit exponential also stay in review. The syntax for scalar limits and integrals applies only to extracting an unconditional result from a completion. The verifier does not execute the calculus in that response.

## Development evidence

The original development protocol decided **218,797 of 440,433** generations, up from 218,753 at `da9512b`. All 44 new decisions matched a reference through a universal plain-e identity. The replay retained every previous decision. Among continuing abstentions, 205 diagnostics changed to inconclusive, 55 to parse failure and 6 to resource limit. The report records the exact status counts and both native binary hashes. [Development replay](exponential-values-development.json) · [Release gate](v0.2.0.md)

All 44 newly decided responses had one independently readable terminal box. A separate parser compared the two exact polynomials, and a SymPy calculation checked each of the 27 distinct original questions. The audit also perturbed the reference and added a competing declaration to the visible response. The calculations use the source question only for evaluation. [Oracle, original formula transcriptions and controls](exponential_values.py)

- For prompt `ffb8cfa99c2f`, the base (n+1)/(n−1) tends to 1, and 2n times the difference from 1 tends to 4. The limit is e⁴. The oracle checks both one-sided limits for finite input points.
- For `94b400a6e2a7`, integrating x + 2 log(x)/x from 1 to e gives (e²+1)/2.
- For `2418f8050639`, the substitution u = √((2−x)/(2+x)) sends the endpoints 0 and 2 to 1 and 0. The integral becomes half the integral of exp(u) from 0 to 1 and gives (e−1)/2.

## Timings

On 32 shuffled exact exponential pairs, VeriMath and Math-Verify 0.9.0 each correctly accepted 16 and rejected 16. The previous build abstained on all 32. The candidate measured 18.05 µs median, 26.5 µs p95 and 28.66 MiB peak process memory. Math-Verify measured 23.37 ms median, 30.72 ms p95 and 71.48 MiB. On 32 unchanged scalar controls, the median of four interleaved process throughput measurements was 205,067 pairs/s before and 209,703 after. The measurements describe these workloads on one Windows machine. [Measurements, environment and workload fingerprint](exponential-values-timing.json)

Build the previous wheel from `da9512b8adadd214abb3d767c9c2948070669551` and the candidate with `maturin build --release --locked`. Install each in a separate Python environment with the [benchmark dependencies](stable.md). Set DATA to the [pinned source shards](openr1-v010-shards.json). The review file contains full responses and stays local.

~~~sh
python -m verimath check-labels examples/exponential-values.jsonl
python benchmarks/exponential_values.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/exponential_values.py DATA --previous-python OLD_PYTHON --timing --output timings.json
~~~
