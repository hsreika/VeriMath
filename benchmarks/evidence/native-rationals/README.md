# Exact coefficients in the VeriMath verifier

[Research and source links](sources.md) · [Reproduce the measurements](reproduce.md) · [Results and intervals](results.json) · [Engine diff](https://github.com/hsreika/VeriMath/compare/e7a51e9607be0359ab321b2b2b778dae32f42ffd...a1ef8ebe3d012e421c0eaf7e10e6d5ff3266d07c)

**Default OpenR1 development throughput increased 12.3%** in a paired comparison of `e7a51e9` and `a1ef8eb`. P99 latency fell 14.9%. Both builds returned identical results on all 440,433 generations, including every review, diagnostic and witness. The optional exact choice mapping also matched. This is an engineering comparison of two development revisions on Windows. Both have the same public version string.

![OpenR1 improvements with 95% intervals and peak working sets for three retention workloads. The corresponding tables follow.](performance.svg)

## What changed

Many development responses put a short answer inside a much longer explanation. We changed the storage and processing costs of that answer while keeping the verifier's decisions and resource rules fixed. The new code uses the existing Rust dependencies. Blood served as a reference implementation and as an independent numerical comparison.

| Change | Reason and constraint |
| --- | --- |
| [Hybrid rational coefficients](../../../src/rational.rs) | Store reduced fractions with a signed 64-bit numerator and a nonzero unsigned 64-bit denominator inline. Box a large ratio only when a reduced component exceeds that range. |
| [Polynomial storage](../../../src/algebra.rs) | Put a constant directly in the polynomial. Expose the zero polynomial as an empty coefficient slice. Retain bounded dense convolution at positive degree and the separate multivariate representation. |
| [Short literals](../../../src/parser/literal.rs) | Recognize a complete short signed number or a fraction of two unsigned integers. Use the ordinary parser on any uncertain grammar or syntax-limit case. Preserve the original token, depth, bit, work and offset behavior. |
| [Completion processing](../../../src/extraction.rs) | Look for an assignment sign on the last trimmed line before scanning for a display opener. Lowercase short qualifier words on the stack. Check the Markdown exception only for suffixes that can make a box an operand. All history and conflict checks still apply. |

### Why the arithmetic is exact

Write two reduced fractions as `a/b` and `c/d`, where the denominators are positive. Zero has a single representation, `0/1`. Every constructor reduces before selecting a representation or accepts a result already proved reduced. This makes structural equality and hashing consistent, even after an operation moves through arbitrary precision and back. Equal inputs constructed with a large common negative factor must end up identical.

* **Addition and subtraction.** Let `g = gcd(b,d)`, `B = b/g`, `D = d/g` and `t = aD ± cB`. Both `a` and `D` are coprime to `B`, so `t` is coprime to `B`. The same argument applies to `D`. Only `h = gcd(|t|,g)` remains to cancel. Return `(t/h) / (B × (d/h))`. Each signed cross-product fits in 128 bits. The sum might overflow, so a failed checked addition restarts from the original operands with arbitrary precision.
* **Multiplication and division.** Division first excludes a zero divisor. Work on unsigned magnitudes, including the magnitude of `i64::MIN`. For four components below 2³¹, the two unreduced products fit in 62 bits. One GCD suffices. Wider operands cancel cross factors first. Even a reciprocal numerator of `u64::MAX` multiplied by 2⁶³ is less than 2¹²⁷. The denominator product fits in an unsigned 128-bit value.
* **Large values.** One remainder reduces a multiword and a word operand to a word-sized GCD. Exact division by one can borrow its input. Equal big denominators need only a comparison of numerators. Other comparisons use exact cross-products. Conversions to the existing large-ratio interface borrow a stored large value and materialize a ratio for small values only where needed.
* **Budget and domain.** The same stored-coefficient bit checks run after arithmetic. Shortcuts cannot erase a prior resource failure. In particular, a polynomial division by a nonconstant does not acquire a larger domain. The rational-function verifier still tracks original exclusions. No exact decision passes through floating point.

## OpenR1 development replay

One validation pass per build compared every generation by original coordinates. Two distinct configurations ran against the same 217,148 development rows. Of 3,333 rows with an eligible optional mapping, only 1,966 generations used the alternate route. The 27,553-response timing sample is a subset of those 440,433 generations. The study used a prefiltered cache and never read the held-out partition.

| Outcome, identical in both builds | Default | Optional value mapping |
| --- | ---: | ---: |
| Equivalent | 218,659 | 220,503 |
| Non-equivalent | 4,744 | 4,763 |
| **Decisions** | **223,403** | **225,266** |
| Unsupported expression | 107,062 | 105,097 |
| Inconclusive | 96,906 | 97,008 |
| Parse failure | 11,880 | 11,880 |
| Resource limit exceeded | 1,182 | 1,182 |
| **All abstentions** | **217,030** | **215,167** |
| **Decision coverage** | **50.72349%** | **51.14649%** |
| Newly decided / lost / reversed | 0 / 0 / 0 | 0 / 0 / 0 |
| Changed diagnostics or witnesses | 0 | 0 |

The comparison includes result status, side, UTF-8 byte offset, message and witness. The separate default and optional fingerprints are in [results.json](results.json). There were no timeouts, cancellations or internal failures in the replay. Coverage counts both conclusive outcomes. Agreement with a previous implementation cannot establish answer accuracy, and dataset labels did not arbitrate changes.

### Full workload performance

Each cell shows baseline → optimized. Percentages and 95% intervals use the paired changes across 25 passes. We count time inside the Python verification calls after input preparation. Reading files, routing questions, warming the current block, collecting results and communicating with other processes are outside the timer.

| Metric | Default | Paired change [95% interval] | Optional | Paired change [95% interval] |
| --- | ---: | ---: | ---: | ---: |
| Comparisons/s | 153,867 → 172,800 | +12.30% [11.29, 13.56] | 153,514 → 171,334 | +11.71% [10.72, 12.67] |
| Mean, µs | 6.499 → 5.787 | −10.96% [−11.94, −10.15] | 6.514 → 5.837 | −10.48% [−11.25, −9.68] |
| Median, µs | 4.4 → 4.1 | −6.98% [−9.09, −6.82] | 4.4 → 4.1 | −6.82% [−6.82, −6.82] |
| P95, µs | 17.7 → 15.3 | −13.56% [−14.04, −12.50] | 17.7 → 15.4 | −12.99% [−13.41, −12.92] |
| P99, µs | 36.3 → 30.9 | −14.92% [−15.80, −14.05] | 36.2 → 31.1 | −14.33% [−14.60, −13.54] |
| P99.9, µs | 106.9 → 81.6 | −24.07% [−26.24, −21.79] | 107.7 → 82.6 | −23.49% [−26.45, −21.66] |

Timing resolution produced repeated median values, particularly in the optional mode. A repeated endpoint does not imply zero uncertainty. The active Python loop, including per-call timer and list overhead, took a median 3.138 → 2.815 seconds for the default pass. The corresponding ratios of total process CPU to active wall time were 90.3% → 91.6% of one logical processor.

### Noise and sensitivity

The Ryzen 7 7840HS host ran Windows 11, CPython 3.12.16 and Rust 1.100.1. The serial workers shared logical processor 4 and took turns. Both builds saw every input block in the same order. The randomized schedule exchanged which build went first on each pair. During the full test, system utilization ranged from 31.2% to 73.9%. The Windows processor performance counter on processor 4 ranged from 118.5% to 120.1% of nominal. Its performance limit stayed at 100% with no limit flags. There was no reliable direct CPU temperature reading. Other workloads and thermal effects can still affect absolute rates.

* The baseline compared with itself over 32 sample pairs moved −0.09% [−0.49, +1.44]. The separate warmed sample measured 131,782 → 148,599 comparisons/s over 81 pairs, +13.11% [11.76, 14.62]. Its p99 moved from 39.3 to 33.8 µs. The sample's memory residency, cache history and background activity differ from the full replay.
* A second analysis resampled contiguous groups of eight blocks of prompts. Across all passes the default throughput increase was 12.17% [11.57, 12.80]. It was 11.56% with the baseline first and 12.78% with the optimized build first. The optimized build used less total verification time in 419 of 431 blocks. The four chronological quarters ranged from +11.69% to +12.78%.
* Intervals describe repeatability on this machine. Do not compare a fresh rate with an older absolute number from another session or use the fastest kernel as an overall speedup.

The 25% throughput and 15% median-latency aspirations were above the measured gains. P99 reached the intended 10–25% reduction. There is a clear reason for that difference. On a separately instrumented sample, extraction occupied about 52% of optimized verification time and preparing a reference occupied 26%. Inclusive timers overlap and add overhead. A faster arithmetic operator cannot eliminate the time spent reading a long answer.

## Arithmetic and API measurements

### Native comparison with Blood

All four implementations consumed the same 4,096 deterministic, nonzero, signed fraction pairs, repeated 80 times per timed operation. Both operands came from the same normalization rules. Every result contributed `numerator + 3 × denominator` to a checked sum. Input construction, process startup and printing were outside the timer. Each program ran with a single logical processor available. The columns show median elapsed nanoseconds per result, including the conversion for the checksum, across 35 randomized rounds.

| Operation | Generic num-rational | Baseline VeriMath | Optimized VeriMath | Blood v0.0.23 | Optimized time vs Blood [95% interval] |
| --- | ---: | ---: | ---: | ---: | ---: |
| Add | 574.21 | 558.66 | 15.41 | 18.87 | −16.1% [−20.5, −9.4] |
| Subtract | 552.58 | 529.11 | 14.48 | 17.86 | −13.8% [−19.4, −11.0] |
| Multiply | 714.14 | 32.73 | 10.67 | 14.77 | −24.6% [−33.0, −18.9] |
| Divide | 741.01 | 32.63 | 9.77 | 14.59 | −31.4% [−34.7, −28.6] |

The baseline already reduces some products and quotients using signed 32-bit components. The generic control disables that shortcut. Blood uses its release compiler, LLVM 21.1.8 and the matching rational package. Rust uses LLVM 23.1.5. The [Blood driver](harness/bench.blood) and [Rust coefficient loop](harness/arithmetic.rs) use their respective native representations, including their different extraction costs. Separately, all 16,384 individual Blood results matched Python Fraction. These narrow timings do not rank languages or answer verifiers.

We repeated the comparison for 35 more randomized rounds after consolidating the [reproduction scripts](reproduce.md). The fresh builds reproduced the CLI, Python extension and Blood executable byte for byte. The separate Rust instrumentation binaries changed with the probe source. In the repeat, the optimized Rust loop took 22.9%, 23.2%, 24.9% and 27.4% less time than Blood for addition, subtraction, multiplication and division respectively. The two runs remain separate in [the data](results.json) under `direct` and `independent_rebuild`.

### Rust coefficients in isolation

The Rust-only experiment keeps each result observable with `black_box`. It omits output conversion, parsing and the outer verification budget. These are median nanoseconds per operation over 35 rounds on prepared operand vectors. Each cell shows baseline → optimized.

| Operand distribution | Add | Subtract | Multiply | Divide | Compare |
| --- | ---: | ---: | ---: | ---: | ---: |
| Small integers | 193.70 → 5.71 | 197.07 → 6.08 | 20.70 → 5.95 | 21.29 → 8.17 | 8.75 → 2.68 |
| Small fractions | 516.43 → 12.71 | 539.79 → 13.79 | 30.55 → 12.29 | 31.51 → 12.99 | 94.23 → 2.60 |
| Powers of two in denominators | 459.00 → 21.06 | 451.40 → 21.38 | 20.37 → 8.10 | 19.51 → 8.37 | 100.60 → 2.72 |
| Near the signed word boundary | 1,183.59 → 80.49 | 1,214.55 → 93.56 | 2,890.13 → 150.03 | 2,433.12 → 169.34 | 81.11 → 2.74 |
| Large integers | 2,690.48 → 89.47 | 7,408.86 → 95.80 | 15,268.50 → 121.19 | 16,109.38 → 8,223.83 | 7.53 → 7.81 |
| Large fraction and small fraction | 8,481.47 → 296.43 | 8,284.60 → 320.90 | 10,278.43 → 327.76 | 10,521.43 → 299.69 | 265.17 → 95.04 |
| Two large fractions | 16,682.81 → 6,094.92 | 17,639.45 → 5,998.83 | 20,821.88 → 11,710.16 | 20,059.77 → 10,958.20 | 295.06 → 157.81 |

Small-fraction multiplication and division were about 2.5× and 2.4× as fast using the ratio of medians. Large-integer comparison was effectively unchanged, with a paired time interval of −9.4% to +6.3%. The 35-round repeat measured paired time reductions of 60.9% for multiplication and 58.4% for division. In the alternating-width workload, each sequence constructs a large step and performs four additions and four subtractions. Median time per sequence fell from 3,479 to 222 ns.

The same machine-word GCD remained in the two builds. The small synthetic case measured about 6 ns and the wide case about 85 ns. A Euclidean remainder control was faster on those particular wide inputs and slower on the small ones. Even identical remainder source in different binaries produced different wide timings. We retained the existing implementation and make no claim of a faster standalone GCD. The performance change is in **when and on what inputs** the engine requests one.

### Public calls

These are medians of per-round mean call times, in µs, over 45 randomized pairs. The non-batch cases use one worker. The direct verification cases have the reference cache disabled. The complete [workload list](harness/workloads.py) includes integer, decimal, TeX, polynomial, algebra, calculus, matrix, cached, prepared and parallel cases. Each example must first return the expected result.

| Operation | Baseline | Optimized |
| --- | ---: | ---: |
| Prepare `123.125` | 1.238 | 0.454 |
| Prepare `\frac{1}{2}` | 1.467 | 0.858 |
| Verify `1/2` against `0.5` | 1.978 | 0.993 |
| Same fraction, prepared key | 1.121 | 0.456 |
| Same fraction, both prepared | 0.277 | 0.262 |
| Expand and compare `(x+1)^16` and `(1+x)^16` | 64.931 | 24.024 |
| Sparse `(x^8+1)^4` | 20.920 | 16.644 |
| Expand `(x+2*y)^6` | 15.584 | 9.798 |
| Rational function with an excluded point | 11.252 | 6.303 |
| Product of two 2 × 2 matrices | 14.355 | 6.707 |
| Differentiate `x/(x+y)` with respect to `x` | 9.369 | 7.738 |
| Integrate `x*y` in `x` from −1 to 2 | 4.746 | 3.817 |

Preparing both sides removes most of the work affected by these changes. The initial already-prepared zero and long-decimal comparisons had small time increases whose intervals included zero. The sustained follow-up below uses longer loops to check those cases and obtain better CPU measurements.

### Sustained batches

The follow-up used 17 randomized pairs of 256 calls per workload and build. The repeated batch cycles through 12 public examples 64 times. The distinct batch contains 512 different fourth-power polynomial identities. Both use a 32-entry cache. Throughput counts answer pairs and the pooled p99 is for a whole batch across 4,352 calls. Process utilization is total CPU time divided by total active wall time, with 100% representing one fully occupied logical processor.

| Workload | Workers | Pairs/s, baseline → optimized | Paired change [95% interval] | P99 ms/batch | CPU utilization |
| --- | ---: | ---: | ---: | ---: | ---: |
| 512 distinct | 1 | 79,687 → 150,597 | +90.9% [86.6, 99.6] | 10.01 → 5.55 | 95% → 97% |
| 768 repeated | 1 | 132,483 → 287,707 | +118.7% [115.1, 120.6] | 9.07 → 4.75 | 97% → 95% |
| 512 distinct | 4 | 265,210 → 472,015 | +73.7% [69.1, 80.2] | 4.28 → 2.90 | 315% → 301% |
| 768 repeated | 4 | 437,375 → 877,399 | +98.7% [87.0, 102.5] | 3.58 → 2.20 | 310% → 289% |

The longer already-prepared trials used 300,000 calls per round. Mean call time changed by +0.96% [−2.35, +2.31] for zero and +0.75% [−3.21, +2.72] for the long decimal. Neither comparison resolved a difference. Independent longer loops for the uncached fraction and degree-16 workloads retained the improvement. These short-input rates should not be projected onto complete model responses.

## Memory and allocation

On this x86-64 build, the rational value shrank from 64 to 16 bytes and the enclosing parsed value from 88 to 56. A term remained 32 bytes. The small representation uses a nonzero denominator as a layout niche. These measurements exclude referenced heap storage and are not ABI guarantees.

The allocator probe measures Rust allocation traffic on the calling thread. It checks five identical counts per case. Prepared operands, input storage and counters are outside the comparison. The OpenR1 row uses the warmed 27,553-response sample and the normal FIFO cache. All other verification rows are uncached calls.

| Workload | Allocation count, before → after | Cumulative bytes, before → after | Peak live bytes, before → after |
| --- | ---: | ---: | ---: |
| `1/2` versus `0.5` | 7 → 1 | 560 → 72 | 360 → 72 |
| Degree 16 expansion | 20 → 16 | 7,976 → 2,376 | 3,720 → 1,176 |
| Rational function | 62 → 34 | 5,928 → 2,520 | 1,936 → 896 |
| Matrix product | 43 → 31 | 30,696 → 17,224 | 16,168 → 9,304 |
| 256 large-fraction products | 5,120 → 2,022 | 215,536 → 93,360 | 304 → 208 |
| 4,096 near-boundary products | 12,288 → 8,192 | 196,608 → 327,680 | 48 → 80 |
| **OpenR1 sample** | **158,959 → 106,681** | **40,152,440 → 23,699,066** | **13,580 → 7,900** |

Sample allocations fell 32.9% and allocated bytes fell 41.0%. Both the original and optimized kernels performed the small-fraction operations without heap allocation. The locked BigInt implementation already stores single-word magnitudes inline. A boxed large result costs additional storage when the numerator only just exceeds the small range. This explains the higher byte count on near-boundary products. The [raw summaries](results.json) include all cases, including increases in peak live bytes.

### Retaining prepared references

Each memory trial starts a new Python process, warms 512 preparations, collects garbage, disables cyclic collection and retains the specified number of separately prepared answers. Each retained group has its first and last answers compared for equality. The following values are medians from 11 paired trials. Total process peak and the change in private memory since warm-up measure different things.

| Retained answers | Peak working set, MiB | Change in peak [95% interval] | Additional private memory, MiB |
| --- | ---: | ---: | ---: |
| 100,000 fractions | 47.12 → 36.04 | −23.2% [−23.7, −23.1] | 24.50 → 12.74 |
| 20,000 degree-16 polynomials | 48.27 → 31.91 | −33.8% [−34.0, −33.5] | 25.73 → 8.54 |
| 45,000 large ratios | 36.23 → 34.98 | −3.2% [−3.6, −2.9] | 13.80 → 12.23 |

The full blocked replay used a peak working set of 114.51 → 114.02 MiB before the final percentile calculations. Its Python input blocks, workers and timing buffers contribute to the total. This single pair of peak observations shows **no material change** in that workload.

### How often the representation changes

A separate, single-pass Rust trace of the development sample counted 36,076 binary coefficient operations. Of those, 331 produced a large result from two inline operands (0.92%), all in products. None of the operations with a large input returned an inline result in this sample. The counters cover the four binary operators, excluding constructors, unary operations and clones.

The seeded arithmetic stress test deliberately exercises a different mixture. Among 1,078,687 binary operations it recorded 210,633 promotions and 25,340 demotions. A further 67,512 chained steps included 25,710 promotions and the same number of demotions. This guards the uncommon fallback path without pretending that its frequency in the generator predicts a user's data.

## What we tried and discarded

These are exploratory experiments on the fixed 27,553-generation selection. Each row compares paired builds within one run. A change of host load, cache residency or neighboring code can change absolute rates. Percentages across different rows must not be added. [Machine-readable comparisons](results.json) include the build labels and uncertainty for the staged measurements.

| Hypothesis and experiment | Observation | Decision |
| --- | --- | --- |
| A small rational can avoid generic reduction and copying. | The first hybrid improved warmed sample throughput 6.9% across 24 pairs. Comparing two large integers regressed from 6.34 to 81.42 ns. | Keep the representation experiment and correct the comparison regression. |
| Avoid long GCDs when one operand fits a word and exploit equal denominators. | The next numeric prototype measured +8.1% over 24 pairs. The direct equal-denominator refinement later brought large-integer comparison to 6.01 ns against 6.03 ns. | Use the optimized large-value paths and retain a specific comparison benchmark. |
| The choice of fallback layout matters even for small inputs. | On this target, storing a large ratio in the enum took 64 bytes, a conventional pointer layout took 24 and the nonzero-denominator layout took 16. Across a 15-round comparison, the boxed layout cut degree-16 time 62.1% versus 54.1% with inline large values. A shared pointer had no consistent advantage and allocated slightly more bytes. | Box the fallback and use ordinary value ownership. |
| A bounded decimal accumulator can skip generic digit conversion. | The independently rebuilt decimal prototype measured +9.6% on the warmed sample in 24 pairs. The integrated numeric build later measured +12.0% in 32 pairs. | Keep the short path with general conversion for larger inputs. |
| A complete literal need not allocate a token vector. | On the paired decimal preparation workload, the numeric build cut time 37.2% and the signed literal path cut it 58.1% against the same baseline. The standalone fraction extension later removed another 2,615 sample allocations. | Restrict recognition to the complete grammar and test all low-budget transitions. |
| Avoid scanning irrelevant parts of long completions. | In a 32-pair block trial, the literal build ran 10.8% above baseline and the guard refinements ran 12.1% above it. The sample lost 3,366 allocations. | Keep simple work avoidance. The incremental timing difference alone is not conclusive. |
| A scalar polynomial should not require a separate heap vector. | With the same extraction path, the sample fell from 148,739 to 109,296 allocations. A 34-pair comparison moved from +13.6% to +16.7% against the baseline. | Inline constants and retain dense storage at positive degree. |
| Store the first eight tokens on the stack. | Allocations fell to 98,400, but throughput changed just +0.48% [−1.71, +1.65]. Fraction verification got slower on this prototype. | Reject the larger stack frame and extra dispatch. |
| Index the reference FIFO. | Throughput fell 1.85% [−3.94, −0.17] over 33 pairs and the index allocated 405,343 more bytes. Reversing lookup order would have changed 707,405 key comparisons to 707,610 on the sample. | Keep the bounded linear scan and prepared-reference API. |
| Replace the existing tag scanner. | A substring search for the common tag suffix took 17.4% longer. Alternative byte loops had intervals spanning zero. A choice-cue skip table cost 76.8% more time. | Keep the existing portable byte search. |
| Reduce small products once after multiplying. | Compared with the preceding hybrid, the 31-bit branch cut ordinary fractional product time by 29.9% and quotient time by 27.0% across 25 pairs. Trying two checked full-word products first added about 28%. A power-of-two branch helped dyadic multiplication but hurt dyadic division. | Keep the bounded branch only. |

An early incremental build reused an older binary. We discarded its timings and the workload comparison containing it. The replacement used a fresh target directory. The final baseline and optimized builds each used their own fresh target and recorded their binary hashes. Seven additional fresh builds of each revision reproduced those hashes exactly.

## Build cost and compatibility

| Windows x86-64 release build | Baseline | Optimized |
| --- | ---: | ---: |
| CLI bytes | 2,327,040 | 2,227,712 |
| Python extension bytes | 2,560,000 | 2,462,720 |
| Median build time, seconds | 46.86 | 45.83 |

Seven paired builds used fresh target directories and warmed dependency caches. The median paired build-time change was −3.48% [−4.60, −1.07]. There are few observations, and these figures include neither fetching dependencies nor packaging a wheel.

## Correctness checks

* **Exact coefficients.** The [Rust oracle](harness/stress.rs) generated 270,000 operand pairs from ten distributions, including shared factors, full-width magnitudes, opposite signs, reciprocals and up to 4,096-bit values. It checked 1,078,687 defined binary results against reduced BigRational values. The generator skipped 1,313 divisions by zero. Separate error-path tests check undefined division. It also exercised order, equality, hashing, 92,000 reconstructions, unary operations, repeated promotions, demotions and exact signed-sum overflow recovery. Zero mismatches.
* **Independent mathematical checks.** The [public API oracle](harness/oracle.py) compared 71,288 generated cases, 60,488 with independent expectations. These include exact Fraction calculations, integer identities, restricted domains and membership checks. All agreed. Additional checks cover batches, streams, concurrent prepared references and alternate keys.
* **Parsing and limits.** Differential runs covered 166,493 parser and extraction cases including the development sample, 48,256 fraction syntax and budget cases, and 1,399 decimal, witness, limit and offset cases. Each matched the corresponding baseline. Counts overlap across suites. The permanent Rust tests also compare the short path with the token parser at each work boundary.
* **Integration.** The complete Python suite passed 763 tests with the optional integrations installed. The Rust workspace, reduced feature sets, doctests, formatting, Clippy, rustdoc and dependency checks passed. Python and Rust each passed 1,051 labelled cases. The separate contract check found zero differences on 377 comparisons.
* **Distribution and WebAssembly.** Local checks built the crate, wheel, source distribution, Node package, browser module and offline checker. The packaged Rust consumer, clean Python install, offline npm install, TypeScript example and all 11 Node tests passed. Chromium, Firefox and WebKit each checked 1,395 module decisions and the offline interface. AddressSanitizer completed 250,000 fuzz executions from an empty corpus with seed 20261226 and maximum input length 2,048.

### Known boundary and next experiments

The default completion verifier accepted `I guess it is \boxed{2}` against `2` in both revisions. Both instead requested review for `My guess is \boxed{2}`. This is a pre-existing limitation in handling tentative language. Fixing it would change verification outcomes and calls for a separate extraction review.

The next performance experiments should start with the cost of validating long reasoning blocks and checking prior declarations. Preserve nested-marker diagnostics, answer precedence and byte positions, and test the entire development sequence again. For large exact arithmetic, measure the widths just beyond inline storage separately from long multiword operands. For batches, examine scheduling costs at different input sizes before raising parallelism. A new cache or a second polynomial representation would need a benefit beyond the already measured prepared-reference and dense paths.
