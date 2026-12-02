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
