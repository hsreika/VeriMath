# Reviewing a batch of model answers

The RC26 `batch --review` report grouped **18 mismatches and 1,127 ungraded answers** into 29 diagnostic groups on 2,048 OpenR1 responses. The largest group contained 550 answer keys with an unrecognized variable, function or command. The same diagnostic appeared on the submission side 113 times. A reviewer investigating answer-key coverage can start with lines 5, 6 and 8. For submission coverage the first examples are lines 43, 55 and 90. [Raw report and timings](batch-review-results.json) · [CLI example](../docs/cli.md#review-a-batch) · [Recorded terminal session](../examples/batch-review.cast)

## Where the ungraded answers came from

| Source of abstention | Rows |
| --- | ---: |
| Answer key | 714 |
| Submission | 408 |
| Comparison with no single operand identified | 5 |

These counts describe what the verifier could grade under the selected policies. An unsupported key may contain valid mathematics. For example, 69 keys used an ambiguous pair or list. The sample retains the original math and choice settings. Assigning a different answer type requires checking the question. [Dataset and grading method](diagnostics.md)

We compared the actual output files from the RC25 wheel, the RC26 wheel and RC26 with review enabled. All 2,048 verdict records, their order and their bytes agreed. All runs returned exit 2 because eight rows exceeded a resource limit. Counting the RC25 records independently in Python reproduced every RC26 group, count, sample line and tie order. Opening the first example in each group with `explain --line` reproduced its diagnostic on the original input. These checks measure reporting fidelity. They do not establish ground truth for the 18 differences.

## End-to-end cost

| Complete 2,048-row workflow | Median | p95 |
| --- | ---: | ---: |
| RC25 grading | 190.55 ms | 213.01 ms |
| RC26 grading | 188.66 ms | 213.57 ms |
| RC26 grading with review | 192.78 ms | 224.67 ms |
| RC25 grading followed by Python aggregation | 208.43 ms | 233.66 ms |

Collecting review groups in the native pass added **4.13 ms** to the RC26 median on this machine. Grading with RC25 and reading the verdict file back in Python took **15.64 ms** longer than the native review workflow. The comparison includes wheel CLI process startup, the original 30.2 MB JSONL read, grading and writing the same verdict file. The Python aggregation ran in the already-started benchmark driver, streamed that file and serialized the corresponding summary in memory. Both workflows retain a count and at most three source lines per reason. Input preparation and validation were outside the timers.

## Reproduce

The recorded run used Windows 11 x64, AMD Ryzen 7 7840HS, CPython 3.12.16 and a Rust 1.100.1 release build. Install the candidate in the driver environment, and the RC25 wheel in a second environment. The script rebuilds the pinned workload using the first 1,024 rows of each shard and each row’s first generation in full. After warming each command once, it rotates their order over 21 measured runs. The p95 is the 20th ordered time. Filesystem caches could persist. [Driver](batch_review.py) · [RC25 wheels](https://github.com/hsreika/VeriMath/actions/runs/46870989735) · [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install . pyarrow==26.0.1
python benchmarks/batch_review.py shard0.parquet shard1.parquet --baseline-python PATH_TO_RC25_PYTHON --output local-review.json
~~~
