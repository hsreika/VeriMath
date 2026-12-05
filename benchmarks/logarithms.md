# Exact real logarithms on the development branch

The default verifier now compares answers such as `ln(5)/24`, `1+ln(6/5)` and `log_2(3)`. This grades a submitted scalar value. A question that asks for an integral can benefit when its reference and submission both give the evaluated result. [Labelled examples](../examples/logarithms.jsonl) · [Terminal recording](../examples/logarithms.cast)

| Reference | Submission | Decision |
|---|---|---|
| `ln(6)` | `ln(2)+ln(3)` | Equivalent |
| `ln(2)` | `ln(2)+1/10^30` | Different |
| `log_2(3)` | `ln(3)/ln(2)` | Equivalent |
| `log_{1/2}(8)` | `-3` | Equivalent |
| `1` | `log(10)` | Review, base unspecified |
| `log_2(3)` | `log_5(7)` | Review, cross-products outside the proof rules |

Use parentheses around compound arguments and braces around a multi-digit or fractional base. TeX commands such as `\ln\left(\frac{6}{5}\right)` and `\log_{2}{3}` work. An ungrouped numeric atom can end at a plus or minus sign. Write `ln(2/3)` or `ln(2)/3` to specify the scope of a division. Symbolic arguments, complex logarithms, arbitrary products of logs, and ordering logarithms against inequality boundaries remain outside this fragment. A boxed value that supplies the argument of a recognized logarithm goes to review.

## How the decision works

Factor the reduced positive rational argument into primes. Its natural logarithm becomes a sum of integer multiples of each prime's natural logarithm. For example, ln(12/5) becomes 2 ln(2) + ln(3) − ln(5). Rational scaling, addition and subtraction give exact rational coefficients. Change of base introduces a quotient of two such expressions. Each expression may also contain a rational constant. Base one and nonpositive arguments or bases go to review. Factorization accepts up to 32 bits for each numerator and denominator. A linear form holds at most 32 terms, including its constant. The caller’s work, size and time limits still apply.

The constant 1 and the logs of distinct primes are linearly independent over the rationals. Clear the denominators of a proposed relation and exponentiate. This gives an integer power of e equal to a positive rational number. Transcendence of e forces that power to have exponent zero. Unique prime factorization then forces every remaining exponent to be zero. Consequently the verifier can recognize a zero denominator, test exact proportionality and reduce every rational-valued quotient in this representation.

A common normalized denominator lets the verifier compare the numerator coefficients directly. Proportional nonzero numerators with different normalized denominators also prove inequality. Some other comparisons would require identities between products of logs and return inconclusive.

## Focused benchmark

The comparison uses 32 authored TeX pairs, split evenly between equivalent and different. The equal pairs use the real product, quotient, change-of-base and integer-power laws. Adding 1/101 gives a known unequal partner. Each engine receives the same explicitly grouped input. Parsers, verifier settings, corpus digest, build hashes and machine details are recorded alongside the results. [Benchmark script](logarithms.py) · [Measured results](logarithm-results.json) · [Shared timing and competitor adapters](trig.py)

| Engine | Correct of 32 | False accepts / rejects | Abstained | Median / p95 µs per pair | Pairs/s | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|
| VeriMath v0.1.1 | 0 | 0 / 0 | 32 | 0.70 / 0.80 | 914,286 | 27.48 |
| VeriMath development | 32 | 0 / 0 | 0 | 10.45 / 16.70 | 82,880 | 27.82 |
| Math-Verify 0.9.0 | 32 | 0 / 0 | 0 | 38,217.85 / 52,734.90 | 33.2 | 71.99 |
| SymPy 1.14.0 with Lark | 32 | 0 / 0 | 0 | 97,641.55 / 127,227.20 | 10.5 | 67.79 |

Each engine ran in a separate process on one Windows machine, with one warmup and three timed passes in the same order. Latency includes parsing and checking both answers. Throughput uses the median whole-pass time. Memory is the peak process working set. The stable timing measures abstentions. These numbers describe this short workload.

## OpenR1 development sample

We screened the first 4,096 questions in pinned shard zero for reference text containing `\ln`, `\log` or `\exp` and graded every generation for the 25 matching questions. Stable v0.1.1 abstained on all 50 responses. Development accepted 14 across seven questions, returned unsupported for 34 and inconclusive for two. We checked each decided reference and boxed submission against a separate solution of its question. This selected development sample gives no estimate of overall accuracy or held-out coverage. [Dataset revision and shard hashes](openr1-v010-shards.json) · [Per-response results](logarithm-results.json)

| Shard row | Independent check |
|---:|---|
| 247 | The positive root of t² − t − 6 is 3, so setting t = 2ˣ gives ln(3)/ln(2). |
| 407 | Set t = √((2−x)/(2x+2)). The integral becomes the integral of t(4t−1)/(3(4t+1)) from 0 to 1, giving ln(5)/24. |
| 730 | The quadratic coefficient gives 24 − 8a = 4, hence a = 5/2. Integrating 1/x from e/2 to a gives ln(5) − 1. |
| 1046 | The arc length integrand simplifies to (x²+1)/(x²−1) on [3,4]. Its integral is 1 + ln(6/5). |
| 2073 | Integrating the positive cosecant on [π/3,π/2] gives ln(3)/2. |
| 3110 | Set t = √((x+2)/(x−2)). The integral becomes the integral of t(t+1)/(2(t−1)) from 2 to 3, giving 9/4 + ln(2). |
| 3368 | Taking derivatives in the given zero-over-zero limit gives (−2)/(−ln(2)). |

The audit reads each final box through SymPy's Lark parser. It explicitly groups a bare numeric logarithm before a following sum or difference, where Lark produces two parses. The original submissions and reference text go into both VeriMath builds verbatim.

## Reproduce

Use Python 3.12 and two environments. Install `verimath==0.1.1` and `psutil==7.2.2` in the baseline environment. Use the development checkout for the commands below. The shard argument adds the 50-response replay. Omit it for the authored comparison alone. [Dataset download procedure](stable.md#openr1-all-questions-and-generations)

~~~sh
maturin develop --release --locked
cargo test --locked -p verimath --test contract logarithms
python -m verimath check-labels examples/logarithms.jsonl
python -m pip install sympy==1.14.0 math-verify==0.9.0 latex2sympy2-extended==1.11.0 lark==1.2.2 psutil==7.2.2 pyarrow==26.0.1
python benchmarks/logarithms.py --baseline-python /path/to/stable/python --shard data/openr1/all/train-00000-of-00020.parquet --output logarithm-results.json
~~~
