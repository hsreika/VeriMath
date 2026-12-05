# Exact square roots on model answers

RC11 made 909 mathematical decisions on 2,048 complete OpenR1 answers. The published RC10 wheel made 835. All 835 kept their previous decision. Each of the 74 newly accepted answers matched its answer key under an independent symbolic calculation. [Field results with row IDs and input hashes](radicals-results.json)

| First generation, first 1,024 rows | RC10 decisions | RC11 decisions | Additional matches confirmed by SymPy |
| --- | ---: | ---: | ---: |
| First `all/train` shard | 397 | 443 | 46 |
| Second `all/train` shard | 438 | 466 | 28 |

Both versions received the complete model response, the original answer key and the same question-derived choice policy through the installed JSON Lines CLI. The inputs include every row in each sample. Eight rows reached a resource limit in both versions. One new decision compared `(13 − 2√30)/7` against the same value written as a boxed display fraction.

## Independent checks

The reference calculation identified 118 square-root keys in a restricted numerical TeX grammar. It could independently read a single terminal answer and label 77 pairs. For each, SymPy's Lark parser read both expressions, and the minimal polynomial of their difference determined exact equality. All 77 were matches. RC11 accepted 74 and abstained on three. Two used implicit multiplication before a parenthesis and one had an irrational expression inside a square root. The other 41 lacked a candidate readable under the independent check. [SymPy parsing documentation](https://docs.sympy.org/latest/modules/parsing.html) · [Driver and selection rules](radicals.py)

The sample provided no independently labelled natural mismatch among those 77 pairs. To check wrong answers on realistic output, the driver rotated the independently readable model responses between questions, retaining the entire completion and checking that its value differed from the receiving key. VeriMath rejected 72 of the 77 reassigned responses, abstained on five and awarded credit to none. It also rejected all 74 controls produced by adding exactly 1/101 to each newly decided key. These deliberately mismatched pairs measure a different population from naturally wrong model responses.

## Timing

The scalar timing workload contains 32 small pairs with prepared reference answers. For each of 16 distinct keys, one response gives an equivalent square-root expression and one adds 1/101 to it. Both engines classified every pair correctly. The timer covers candidate parsing, comparison and Python result retrieval. Each engine received one warm-up and 21 timed sweeps, with its ordinary internal caches available. The p95 is the 20th ordered time.

| Warm time per 32 pairs | Median | p95 |
| --- | ---: | ---: |
| VeriMath RC11, release wheel | 0.168 ms | 0.278 ms |
| Math-Verify 0.9.0, LaTeX extraction | 124.438 ms | 143.898 ms |

Math-Verify received dollar-delimited TeX with its LaTeX extractor and fallback strings disabled. Windows process-level timeouts were disabled for that measurement. These figures measure small, repeated scalar inputs. The field coverage experiment used full completions and was evaluated separately. [Raw timings](radicals-results.json)

An initial three-process check on the existing 128-pair fraction and polynomial workload gave overlapping but noisy results, with serial medians of 0.448 ms on RC10 and 0.534 ms on RC11. A follow-up alternated version order across eight paired fresh processes and measured 201 sweeps per mode in each process. The median of the serial medians was 0.417 ms on RC10 and 0.408 ms on RC11. With four native workers, the corresponding times were 0.170 ms and 0.168 ms. The short check's apparent slowdown did not recur. [All paired control results](radicals-scalar-baseline.json) · [Control driver](scalar_control.py)

## Reproduction

The host was Windows 11 x64, AMD Ryzen 7 7840HS, CPython 3.12.16 and Rust 1.100.1. Both versions used release builds. Install RC10 in a separate environment, install this checkout in the candidate environment, and download the two pinned Parquet shards. The driver verifies their SHA-256 digests before grading. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install . "math-verify[antlr4_13_2]==0.9.0" sympy==1.14.0 lark==1.2.2 pyarrow==26.0.1
python benchmarks/radicals.py train-00000-of-00020.parquet train-00001-of-00020.parquet --baseline-python path/to/rc10/python --output local-results.json
python benchmarks/scalar_control.py --baseline-python path/to/rc10/python --output scalar-results.json
~~~

The paired scalar control uses the existing fraction and polynomial fixtures and checks every returned verdict against its ordered label. Each timed sweep includes Python result retrieval.

Windows verification passed 12 Rust tests, 37 executable documentation examples and all 65 Python tests, including 100 generated comparisons against independently constructed SymPy expressions and their exact near misses. The AddressSanitizer fuzz run completed 50,000 inputs with seed 73, including the identity √(nk²) = k√n for nonnegative integer inputs. The recording runs the CLI, the TRL callback, the Python suite and a fresh repeat of the benchmark. Replay it with `asciinema play examples/radicals.cast`. [Terminal recording](../examples/radicals.cast)

## Fractional coefficients on square roots

The v0.2 development engine reads `\frac{5}{4}\sqrt{3}` as five quarters times the principal square root of three. A braced denominator ends before the root. An ungrouped slash still makes a following implicit product ambiguous, and a line break may separate two answers. Both operands must be defined. The Rust evaluator reuses its existing exact radical arithmetic. [CLI recording](../examples/fraction-root.cast) · [Shared contract](../fixtures/contract.json) · [Property and resource tests](../tests/test_radicals.py)

Against the immutable v0.1.1 wheel, the full OpenR1 replay gained **217 decisions**. Coverage went from 222,534/456,559 (48.74%) to 222,751/456,559 (48.79%). Every previously decided generation kept its decision. Of the new development decisions, 203 matched their keys and seven differed. All seven new held-out decisions were matches. We fixed the independent expression reader on development cases. A subsequent blind evaluation on the 16,126 held-out generations confirmed all seven new decisions with that same reader. The held-out report exports aggregate outcomes and the oracle source hashes. [Frozen-oracle evaluation](fraction-root-holdout.json) Another 122 previously unsupported generations reached a more specific extraction or parse diagnostic and still went to review. [All transitions](fraction-root-transitions.json) · [Complete replay and shard hashes](fraction-root-replay.json)

We independently extracted the final box for each of the 210 development cases and compared the two scalar expressions using exact SymPy arithmetic. One adjacent three-factor product used a separate full-match reader for a rational coefficient, an integer square root and π. All comparisons agreed. For example, at 13/500 the key and second response differed by a factor of two. At 11/9190 the rational factor, square root and π could be reordered without changing the value. This validates the comparison with each recorded key. It leaves open whether the key answers every part of the question. [Oracle and method](fraction_root_review.py) · [Verdict digest and timings](fraction-root-review.json)

| Warm scalar calls, 32 labelled pairs | Decisions | False accepts / rejects | Median / p95 per 32 | Pairs/s at median | Peak process MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| PyPI v0.1.1 | 0 | 0 / 0 | 0.060 / 0.076 ms | 535,117 | 27.54 |
| Development engine | 32 | 0 / 0 | 0.159 / 0.163 ms | 201,385 | 27.57 |
| Math-Verify 0.9.0 | 32 | 0 / 0 | 83.525 / 88.964 ms | 383 | 70.67 |

The input consisted of 16 exact radical identities and 16 perturbations by 1/101. Each engine ran in a fresh CPython 3.12.16 process on Windows 11 x64, Ryzen 7 7840HS. Each process warmed its grading path and timed 21 serial sweeps, reusing the same 32 pairs with ordinary library caches. p95 is the twentieth ordered sweep. Memory includes the interpreter and imported packages. The PyPI timing measures abstentions. The broader pinned comparison also exercises MathHook, SymPy, Python Fraction and TeXForm on their documented workloads. [Full comparison, compiler and dependencies](fraction-root-comparison.json)

### MATH-500 external check

We ran all 500 supplied worked solutions with the default completion policy against their stored keys. Both versions returned the same 36 matches and 464 abstentions. Of those abstentions, 244 reported text after the final box and 119 found a box used as an operand in a larger expression. These are reference solutions, so this measures how well the policy handles their presentation. Independently, Python Fraction constructed one exact equivalent and one different value for each of 366 rational keys. Both engines got all 732 controls right. The input file stays outside the repository. Cross-dataset question overlap was not assessed. [Pinned dataset](https://huggingface.co/datasets/HuggingFaceH4/MATH-500/tree/6e4ed1a2a79af7d8630a6b768ec859cb5af4d3be) · [Results and diagnostics](math500-fraction-roots.json) · [Driver](math500.py)

### Reproduce the development comparison

Build the development wheel with `maturin develop --release --locked`. Install the benchmark requirements, PyArrow 26.0.1 and Lark 1.2.2 in that environment. Create a second environment with the published `verimath==0.1.1`, PyArrow 26.0.1 and psutil 7.2.2. Obtain the pinned OpenR1 shards as described in the stable report and download the pinned MATH-500 test file. The development review file contains original responses and belongs in a local data directory. Both source and public builds may report the same package version. The comparison records native binary hashes. [OpenR1 data](stable.md#openr1-all-questions-and-generations) · [MATH-500 test file](https://huggingface.co/datasets/HuggingFaceH4/MATH-500/resolve/6e4ed1a2a79af7d8630a6b768ec859cb5af4d3be/test.jsonl)

~~~sh
python benchmarks/openr1_compare.py data/openr1/all --baseline-python /path/to/published/python --review data/changed.jsonl --output transitions.json
python benchmarks/fraction_root_review.py data/changed.jsonl --baseline-python /path/to/published/python --output review.json
python benchmarks/fraction_root_holdout.py data/openr1/all --baseline-python /path/to/published/python --output blind-holdout.json
python benchmarks/openr1_full.py data/openr1/all --output replay.json
python benchmarks/math500.py data/math500.jsonl --baseline-python /path/to/published/python --output math500.json
python benchmarks/run.py --rounds 12 --check-contract --output comparisons.json
~~~

## Principal fourth roots

On the v0.2 development branch, `\sqrt[4]{12}`, `sqrt(2*sqrt(3))` and `sqrt(sqrt(12))` denote the same positive number. Raising each to the fourth power gives 12. The grader distinguishes nearby decimals in exact mode and reports an undefined negative radicand even under multiplication by zero. [Recorded CLI examples](../examples/fourth-roots.cast) · [Mathematical contract](../docs/semantics.md#exact-fourth-roots-on-the-v02-development-branch)

### Independent arithmetic checks

The timed corpus has 16 exact equalities and 16 perturbations by `1/101`. Twelve equalities use positivity and fourth powering. Four use `(r+1)(r−1)(r²+1) = n−1` for `r` the positive fourth root of `n`. The development engine, SymPy and Math-Verify each accepted all 16 equalities and rejected all 16 perturbations. The public v0.1.1 engine abstained on all 32. [Generator](fourth_roots.py) · [Machine-readable results](fourth-roots-results.json)

| Engine | Decisions / 32 | Median / p95 per pair | Pairs/s | Peak process MiB |
| --- | ---: | ---: | ---: | ---: |
| VeriMath v0.1.1 | 0 | 1.3 / 1.4 µs | 631,164 | 29.80 |
| VeriMath development | 32 | 6.35 / 26.3 µs | 94,647 | 27.66 |
| Math-Verify 0.9.0 | 32 | 2.81 / 9.74 ms | 260 | 70.68 |
| SymPy 1.14.0 | 32 | 113.81 / 298.86 ms | 7.2 | 69.48 |

One Windows x86-64 machine ran each engine in a fresh CPython 3.12.16 process, with one warm-up and three timed sweeps of the same shuffled TeX inputs. Measurements include parsing and comparison. Process memory includes Python and imported libraries. The stable engine's timing measures abstentions. The SymPy run uses its Lark TeX parser and simplification of the difference. Math-Verify uses strict LaTeX extraction with fallback disabled. These measurements describe short fourth-root inputs. [Benchmark adapters](trig.py)

### Six original model responses

We selected every stored key containing an explicit fourth root in the first 4,096 questions of development shard 0. Three questions qualified. Both generations for each were replayed intact with the original key. Stable v0.1.1 abstained on all six. The development engine produced four scalar matches and two abstentions. This is a feature-selected development sample. [Row IDs, hashes and outcomes](fourth-roots-results.json)

| Row | Independent review | Development result |
| --- | --- | --- |
| 931 | With `t⁴=5`, expanding `(1+t)²(4−3t+2t²−t³)` gives `4+5t−t⁵=4`. The positive scalar key `1+t` is correct. The prompt also asks for a generalization that the key omits. | Both boxed scalars matched. The requested generalization needs separate review. |
| 1429 | The left side of the inequality expands from `(x²−2√3)³`, so its solution is the open interval with endpoints `±⁴√12`. | Both went to review because irrational interval endpoints are outside the supported domain. |
| 2229 | Rewriting the positive radicals as powers gives `(8−4)·2^(1/4) + (−9+4+5)·3^(1/15)`. The stored key is the resulting `4·⁴√2`. | Both final answers matched the independently derived value. |

To reproduce, install the published `verimath==0.1.1` and `psutil==7.2.2` in a separate baseline environment. Use a release-mode development build with the pinned benchmark dependencies and PyArrow 26.0.1. The driver checks the first shard's SHA-256 before selecting any rows. [Benchmark dependencies](trig.md#reproduce) · [Dataset download](stable.md#openr1-all-questions-and-generations)

~~~sh
python benchmarks/fourth_roots.py --baseline-python /path/to/stable/python --shard data/openr1/all/train-00000-of-00020.parquet --output fourth-roots-results.json
~~~

## Signed cube roots and rational powers

Across all OpenR1 generations, the development engine made 578 additional decisions relative to v0.1.1. The full comparison includes earlier radical changes and an independent calculation for every newly decided response. [Milestone results and reproduction](radical-milestone.md)

The development grader accepts `cbrt(-16/27) = -2*cbrt(2)/3` and `(-8)^(-1/3) = -1/2` as pairs of equal scalars. The exponent convention uses reduced fractions over the real numbers. A nearby decimal receives a mismatch under exact grading, and a negative power of zero requires review. [CLI recording](../examples/cube-roots.cast) · [Grammar and limits](../docs/semantics.md#real-cube-roots-and-rational-powers-on-the-v02-development-branch)

### Controlled comparisons

The timed corpus uses positive real bases so all three mathematical engines share the same branch convention. Twelve identities follow by cubing positive quantities. Four follow from `(r+1)(r²−r+1)=n+1` with `r³=n`. Perturbing each right side by 1/101 supplies 16 mismatches. VeriMath development, SymPy 1.14.0 and Math-Verify 0.9.0 each produced 16 correct acceptances and 16 correct rejections. Separate signed tests check rational products by exact cubing and use SymPy's `real_root` for negative perfect cubes. The signed tests also cover zero denominators, unimplemented domains and exhausted work budgets. [Shared benchmark driver](fourth_roots.py) · [Signed and domain controls](../tests/test_radicals.py) · [SymPy real-root semantics](https://docs.sympy.org/latest/modules/functions/elementary.html#sympy.functions.elementary.miscellaneous.real_root)

| Engine | Decisions / 32 | Median / p95 per pair | Pairs/s | Peak process MiB |
| --- | ---: | ---: | ---: | ---: |
| VeriMath v0.1.1 | 0 | 1.3 / 1.5 µs | 632,411 | 27.42 |
| VeriMath development | 32 | 6.05 / 22.0 µs | 103,964 | 27.65 |
| Math-Verify 0.9.0 | 32 | 3.28 / 9.18 ms | 258 | 70.80 |
| SymPy 1.14.0 | 32 | 114.71 / 250.82 ms | 7.4 | 68.79 |

Each engine ran in a fresh CPython 3.12.16 process on the same Windows x86-64 machine. One warm-up and three timed sweeps used the same 32 shuffled TeX pairs and the adapters described above. The v0.1.1 timing measures abstentions. Peak memory includes the interpreter and imported libraries. [Raw measurements and engine hash](cube-roots-results.json)

### Review of the original responses

In the first 4,096 questions of development shard 0, six keys contained an explicit cube root and four others matched the driver's grouped fraction exponent pattern. Across all 22 original generations, v0.1.1 returned no decisions. The development engine matched eight scalar submissions and sent 14 to review. The following three derivations independently establish the requested final values for the eight matches. These comparisons grade final answers. They do not assess the accuracy of each step of a model's reasoning. [Selectors, hashes and individual outcomes](cube-roots-results.json)

| Row | Independent answer check | Matches |
| --- | --- | ---: |
| 576 | The base-½ logarithm of 3 is negative. The positive fifth root of ⅓ is below 1. The cube root of 2 exceeds 1, making it the largest of the three. | 2 / 2 |
| 2313 | A negative `x` fails the second-to-third floor comparison, and `0≤x≤1` fails the first. For `x>1`, three strictly increasing floors require `x³≥3`. At `x=∛3` the first three floors are 1, 2 and 3. For `n≥3`, the gap `xⁿ(x−1)≥3(x−1)>1` because `x>4/3`. The lower bound is attained. | 4 / 4 |
| 2865 | The maximum of `n^(1/n)` over positive integers is `∛3`. Its logarithm `ln(n)/n` decreases for `n≥3`. Comparing the first three terms gives `∛3>√2>1` by taking sixth powers. | 2 / 2 |

The other seven keys require a function or named constant, an interval with an irrational endpoint, an antiderivative, a structured multipart answer or a symbolic proof. All 14 submissions went to review on the reference side. This feature-selected sample measures behavior on the named questions. It cannot estimate a change in coverage across OpenR1.

Run the shared driver with the same baseline environment and pinned shard as the fourth-root study above.

~~~sh
python benchmarks/fourth_roots.py --index 3 --baseline-python /path/to/stable/python --shard data/openr1/all/train-00000-of-00020.parquet --output cube-roots-results.json
~~~
