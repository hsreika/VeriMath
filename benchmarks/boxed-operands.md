# When a boxed number is an input

For a key of 4, the published VeriMath v0.1.1 wheel awarded credit for “the square root of the number `\boxed{4}`.” The box contains the input to the square root. The v0.1.2 maintenance build sends this response to review. It accepts “the square root of 16 is `\boxed{4}`” and reports a mismatch when the stated final value differs from the key. The review diagnostic points to the original box. [Recorded CLI examples](../examples/boxed-operands.cast)

The change applies to completion extraction. It recognizes common descriptions of operands to roots, trigonometric functions, logarithms, arithmetic and set operations. It also recognizes an explicit logarithm base in a separate math span. For a finite-set question, a phrase such as “not the finite set” marks a rejected value. Completion extraction still has a limited vocabulary for prose. [Labelled inputs and expected decisions](../examples/boxed-operands.jsonl)

## Focused validation

The 46 authored cases cover 19 matching answers, three mismatches and 24 cases requiring review. The maintenance wheel returned the expected decision on all 46. The v0.1.1 wheel gave credit on 23 of the 24 review cases. The labels describe what the grader can infer from the completion and answer key. [Cases and expected decisions](../examples/boxed-operands.jsonl)

A separate check replayed all 64 original responses to the first 32 questions in pinned OpenR1 development shard zero. Both wheels returned the same decision on every response. A fixed development sample catches unintended changes during editing. Estimating corpus-wide coverage requires the full replay, with held-out questions reported separately. [Versions, input hashes and decisions](boxed-operands-results.json)

One known tradeoff occurs in development shard zero, row 5834, generation 1 (zero-based). The source asks for the missing number in “N is the square of ….” The response ends by saying that N is the square of `\boxed{649}`. Independently, 24 × 25 × 26 × 27 + 1 = 421201 = 649², so the number fills the blank correctly. v0.1.1 accepts the completion. The maintenance wheel sends it to review because the box supplies an operand and the grader does not receive the fill-in-the-blank prompt. An explicit answer of 649 earns credit.

| Wheel | Median / p95 µs on labelled cases | Pairs/s | Peak process MiB |
|---|---:|---:|---:|
| v0.1.1 | 2.3 / 3.2 | 402,098 | 30.57 |
| v0.1.2 maintenance | 1.9 / 3.2 | 450,539 | 30.65 |

Each installed wheel ran in a separate Windows process with its reference cache disabled. The driver warmed the 46-case workload once, then timed 11 sweeps. The memory measurement includes the development sample. The two versions make different decisions on the labelled cases, and these timings describe only this workload. [Benchmark driver](boxed_operands.py)

## Reproduce

Run the first command during editing with the candidate installed. It needs no dataset download. To reproduce the timing and sample comparison, install the published `verimath==0.1.1` and the maintenance wheel in separate environments, with `psutil==7.2.2` in each. The interpreter running the driver also needs VeriMath and `pyarrow==26.0.1` when replaying a shard. Supply `--questions N` to change the default of 32, or omit `--shard` to use only the labelled cases. [Pinned dataset download](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m verimath check-labels examples/boxed-operands.jsonl
python benchmarks/boxed_operands.py --baseline-python /path/to/v011/python --candidate-python /path/to/candidate/python --shard train-00000-of-00020.parquet --output boxed-operands-results.json
~~~
