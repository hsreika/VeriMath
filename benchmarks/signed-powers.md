# Grading signed integer powers

The RC56 source build grades `6.12 × 10^(−2)` as exactly 0.0612. It can also compare a length written as `5 × 10^-3 mm` against a key in meters. A zero base with a negative exponent returns `inconclusive`. [Python examples](../docs/python.md#grading-powers-of-ten) · [17-second recording](https://raw.githubusercontent.com/hsreika/VeriMath/af7957141e70c56f194adc786136c43fec1b9bf8/examples/signed-powers.mp4)

## OpenR1 model responses

Across 68,505 original responses on three pinned shards, RC56 preserved all 33,411 earlier decisions and made four new matches. Another 40 ungraded records changed diagnostics. The driver compares the complete output of both installed CLIs, then tests each new decision against an independently calculated fraction and a tenfold error. [Per-shard counts and verdict hashes](signed-powers-results.json) · [OpenR1 provenance and export method](openr1-import.md#all-generations)

| Question | Responses newly graded | Independent calculation |
| --- | ---: | --- |
| Write 0.000000815 in scientific notation | 1 | Moving the decimal point seven places gives 8.15 × 10⁻⁷. |
| Find the probability of one success in a binomial distribution with mean 6 and variance 3 | 2 | The variance divided by the mean gives 1 − p = 1/2, so p = 1/2 and n = 12. Exactly one success has probability 12/4096 = 3/1024. |
| Estimate the jackpot probability for 100 distinct six-number tickets selected from 45 numbers | 1 | The exact probability is 100/8,145,060. The response gives 1.23 × 10⁻⁵, which equals the stored estimate to three significant digits. |

Two additional questions produce rationals that exceed the default 1,024-bit limit. RC56 reports that limit for all four responses. A verifier configured for 2,048 bits graded all four and rejected all four tenfold controls. The first key is 2¹⁰⁰⁷ + 2⁻¹⁰⁰⁷. Squaring it gives the nonnegative radicand in the original problem. The second asks for the maximum product of 2,023 roots between zero and one. Its condition makes the products of the roots and their complements equal. Squaring the common product gives the product of r(1−r) over all roots. Each factor is at most 1/4, with equality when every root is 1/2, so the maximum is 2⁻²⁰²³.

On the 144 Khan Academy comparison pairs, coverage rose from 39 to 41. RC56 accepted the equality on source line 166 and rejected the four-order-of-magnitude difference on line 167. Both agree with the suite’s labels. The earlier disagreement over approximate equality on line 225 persists. [Pinned exercises and comparison command](literal-coefficients.md#reproduce-the-comparisons)

## Checking an AQuA answer key

We selected every question in the pinned AQuA-RAT training split that uses the same written solar-to-lunar mass ratio prompt. There are five such questions and 25 numerical options. For each, Python fractions give the ratio from the **question** and the absolute error of each option. Four keys identify the closest option. In row 86248 the stated ratio is (2 × 10³⁰)/(9 × 10¹²), approximately 2.22 × 10¹⁷. B gives 2.5 × 10¹⁷. The stored key selects E, 3.33 × 10¹⁷, and its rationale uses a numerator of 3 × 10³⁰. These are calculations on the quantities printed in the exercise. [Pinned AQuA-RAT data](https://huggingface.co/datasets/deepmind/aqua_rat/tree/33301c6a050c96af81f63cad5562cb5363e88971/raw)

Using the independently selected option as the exact reference for each question, RC56 accepted five original option values and rejected the other 20. On Windows 11 x64 with a Ryzen 7 7840HS and CPython 3.12.16, the uncached Python API took **285.5 µs median** per 25 pairs (p95 446.0 µs). A specialized Python `Fraction` reader for this single numeric format was faster at **202.7 µs** (p95 289.8 µs). Both timed paths parsed the key and option text and returned the same 25 decisions. One warm-up preceded 31 timed trials, alternating method order, with 16 sweeps per trial. The candidate wheel used rustc 1.100.1 and `maturin build --release --locked`. [Harness](signed_powers.py) · [Individual timings](signed-powers-results.json)

## Reproduce

Install RC55 and the RC56 source wheel in separate environments. In the RC56 environment add `pyarrow==26.0.1` and use CPython 3.12. Export all generations for OpenR1 shards 0, 1 and 19 with `python -m verimath.openr1 SHARD --all-generations -o OUTPUT`. The benchmark checks the AQuA file digest and all three export digests before grading. [OpenR1 files and hashes](openr1-generations-results.json)

~~~sh
python benchmarks/signed_powers.py aqua-train.parquet shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC55_PYTHON --output local-signed-powers.json
~~~
