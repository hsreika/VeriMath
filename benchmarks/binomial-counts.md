# Counting questions on OpenR1

The RC50 count rubric graded eight previously ungraded model responses to seven distinct questions. Seven submissions matched the key, and one gave a different integer. All eight one-off errors constructed by adding one to the correct value were rejected. Across the full 33,770-response replay, the default RC49 and RC50 wheels produced byte-identical verdict files. [Row IDs, results and hashes](binomial-counts-results.json) · [Terminal recording](../examples/binomial-counts.cast)

## Why the question determines the rule

We inspected numerical uses of TeX binomial notation in keys and terminal answers on three shards. One question, `5ddef4d9`, asks for the solution of a matrix equation. Its answer `\binom{3}{2}` is a column vector. Treating that expression as an ordinary binomial coefficient would give credit for the scalar `3`. Another question asks for an expected value in a probability problem. Its boxed expression evaluates to about 7.79488245 and its stored key is 7.795. The count rubric applies to neither question.

For the eight reviewed responses, we used the original question to establish that the requested result is a nonnegative integer. We compared the unedited first model response with its original key, independently evaluated both extracted expressions using SymPy and checked the numbers against Python integer calculations. The eight rows were selected during exploration. Two shards contain different first-generation responses to the same alternating-sequences question, and the polygon prompt includes its own answer. These counts measure grading on the reviewed examples. [Pinned source data](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68)

The mismatch was a digit-rearrangement problem. Starting at 1, each step adds one and sorts the digits into descending order. Starting from the first `d`-digit power of ten, it takes `d−1` steps to reach all ones, `8d` steps to reach all nines and one step to reach the next power of ten. The first 2,017-digit number therefore appears at index `1 + 9 × 2016 × 2017 / 2 = 18,298,225`. The model submitted `\dbinom{2026}{10} - 2016`, which equals 314,029,205,130,126,398,094,883,269.

## Timing the two parsers

We timed the eight extracted pairs and eight off-by-one controls on Windows 11, Ryzen 7 7840HS, CPython 3.12.16. Both methods parsed the key and answer every time. The RC50 release-mode Rust wheel (rustc 1.100.1) used a single worker and disabled the reference cache. SymPy 1.14.0 used its strict ANTLR parser (runtime 4.11.1), evaluated the expression with `doit()`, checked for a nonnegative integer and compared the results. Both paths returned the expected decisions on all 16 pairs.

| Method on the 16 extracted pairs | Median time per pair |
| --- | ---: |
| VeriMath count rubric | 5.57 µs |
| SymPy strict LaTeX parsing and exact evaluation | 13.25 ms |

The driver alternates method order, warms both once, then records 11 trials. Each native trial repeats the 16 pairs 100 times, and each SymPy trial processes the set once. The figures are medians of the trial means. Full-response extraction, startup and disk access are outside this timing. [Raw trial values](binomial-counts-results.json) · [Benchmark driver](binomial_counts.py)

To reproduce, install release builds of RC49 and RC50 in separate Python environments. In the RC50 environment, use Python 3.11 or later with `sympy==1.14.0` and `antlr4-python3-runtime==4.11.1`. Export the first-generation files for shards 0, 1 and 19 with the OpenR1 importer, then run the command below. The driver checks all three input hashes. [Shard export commands](parallel-jsonl.md)

~~~sh
python benchmarks/binomial_counts.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC49_PYTHON --output binomial-counts-results.json
~~~
