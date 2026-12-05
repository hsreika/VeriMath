# Exact integer exponentials and an undeclared base

The v0.2 development verifier compares rational expressions in Euler’s number. For example, `(exp(2)-1)/(exp(1)-1)` and `exp(1)+1` agree. It reuses the bounded rational-function engine. A nonzero polynomial with rational coefficients cannot vanish at the transcendental number e. A zero denominator still sends an answer to review. The Unicode symbol ⅇ and integer-argument exp denote the same constant and its powers. The zeroth power of ⅇ and exp(0) both give 1. Other zeroth powers within exponential expressions stay in review, including 0⁰. [Shared examples](../examples/exponential-values.jsonl) · [CLI recording](../examples/exponential-values.cast) · [W3C mathematical entities](https://www.w3.org/2003/entities/2007/w3centities-f.ent)

For plain undeclared e, the automatic grader can prove a polynomial identity for every scalar base. Distinct polynomials can coincide at particular values, so their comparison stays in review. A bare letter, division by the unspecified base, a fractional exponential argument, and mixing a plain symbol with an explicit exponential also stay in review. The syntax for scalar limits and integrals applies only to extracting an unconditional result from a completion. The verifier does not execute the calculus in that response.

## Development evidence

The latest replay added **10 decisions across 8 distinct questions**, bringing development coverage to **218,763 of 440,433**. All 10 were matches. The replay preserved all 218,753 decisions from before exponential support. An independent parser compared the terminal box and reference as polynomials. A separate calculation solved the original limit for each prompt. The verifier abstained on each injected local binding, cancelled denominator and competing conclusion. [Current development replay](exponential-values-guarded-development.json) · [Independent oracle and transcribed source questions](exponential_values.py) · [Release gate](v0.2.0.md)

An earlier implementation at `85d5ca1` decided 44 additional generations. All 44 agreed with independently solved source questions, but a constructed response could bind e to 3 or cancel (e²−1)/(e−1), then present an unconditional answer. The current build sends 34 of those 44 real responses back to review. In a visible derivation the plain base can occur only in a complete, repeated assignment of the submitted positive power to the same result name. A separate assignment of a different value or a conflicting scalar conclusion requests review. A standalone expression and a declared variable continue to use their corresponding rules. [Earlier replay](exponential-values-development.json) · [Adversarial and positive fixtures](../examples/exponential-values.jsonl)

- For prompt `ffb8cfa99c2f`, the base (n+1)/(n−1) tends to 1 and 2n times the difference from 1 tends to 4. The limit is e⁴.
- For `7758dccef84a`, the logarithm of the limit is the limit of (log(2−x)−log(x))/log(2−x) as x tends to 1. The ratio of derivatives tends to 2 from both sides. The original limit is e².
- For `b3297390bcd1`, the base is 1+(n−1)/(n³+2). Multiplying its difference from 1 by the exponent 2n² gives a limit of 2. The original sequence tends to e².

## Timings

On 32 shuffled exact exponential pairs, the current verifier and Math-Verify 0.9.0 each correctly accepted 16 and rejected 16. The pre-exponential build abstained on all 32. The current build measured 21.9 µs median, 31.6 µs p95 and 28.68 MiB peak process memory. Math-Verify measured 20.15 ms median, 29.76 ms p95 and 71.28 MiB. On 32 unchanged scalar controls, the median of four interleaved process throughput measurements was 216,588 pairs/s before and 213,195 after. These measurements describe the specified workloads on one Windows machine. [Current measurements and workload fingerprint](exponential-values-guarded-timing.json) · [Earlier timings](exponential-values-timing.json)

Build the previous wheel from `da9512b8adadd214abb3d767c9c2948070669551` and the candidate with `maturin build --release --locked`. Install each in a separate Python environment with the [benchmark dependencies](stable.md). Set DATA to the [pinned source shards](openr1-v010-shards.json). The review file contains full responses and stays local.

~~~sh
python -m verimath check-labels examples/exponential-values.jsonl
python benchmarks/exponential_values.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/exponential_values.py DATA --previous-python OLD_PYTHON --timing --output timings.json
~~~
