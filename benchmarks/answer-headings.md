# Grading Markdown answer headings

With 3 as the key, the public RC28 wheel and RC29 CI wheel both gave full credit to this response.

~~~text
### Final Answer
2
Final answer: 3
~~~

RC30 returns `inconclusive`. The default TRL callback skips the reward. A single heading followed by a value still grades normally. RC30 agreed with all 84 labelled completion examples. RC29 disagreed with eleven, giving full credit to five ambiguous responses. The policy tests exercise scalar verification, prepared references, ordered batches and TRL rewards under both completion and final-line extraction. [New controls](../fixtures/answer-headings.json) · [Grading rules](../docs/semantics.md#extraction) · [Terminal transcript](../examples/answer-headings.cast) · [Watch the recording](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.30/verimath-rc30-answer-headings.mp4)

## Original model responses

We replayed 33,770 first-generation responses from three pinned OpenR1 shards. The RC29 verdict files matched the hashes from the earlier parallel grading benchmark. We compared complete records including diagnostics and source positions. [Raw transitions, affected line numbers and hashes](answer-headings-results.json) · [Baseline](parallel-jsonl.md)

| Shard | Rows | Byte-identical verdicts | Newly decided | Matches now ungraded |
| --- | ---: | ---: | ---: | ---: |
| 0 | 11,257 | 11,235 | 0 | 6 |
| 1 | 11,257 | 11,238 | 3 | 2 |
| 19 | 11,256 | 11,237 | 6 | 2 |

A separate reader extracted the sole boxed integer or decimal from each newly decided response and compared it to the dataset key as an exact fraction. Eight matched. On shard 19 line 5814 the submission gave 9 against a key of 68. These comparisons assess agreement with the key. Some source prompts request translations or contain inconsistent premises.

Review of the original questions and final sections found nine multipart submissions among the ten withdrawals. On shard 19 line 4549 the question asks for a distribution and an expectation. The response assigns probabilities 0.15, 0.45 and 0.40 to values 0, 1 and 4. Its expectation is correctly 2.05. The key contains only 2.05, so a scalar comparison cannot certify both parts. The coverage cost is visible on shard 0 line 6676, where the response evaluates a sum to 30 and then boxes 30 again. RC30 abstains on that response too. The conflicting-answer error was demonstrated by the labelled controls.

## CLI timing and reproduction

On Windows 11 x64 with an AMD Ryzen 7 7840HS, CPython 3.12.16 and a Rust 1.100.1 release build, RC29 and RC30 took **282.01 and 284.47 ms median** respectively on 3,072 original responses. Their p95 times were **311.26 and 391.90 ms**. Each trial started a fresh installed CLI, read a cached JSONL file, graded with one worker and wrote the verdicts. One warm-up per build preceded 11 alternating measurements. The nearest-rank p95 is the slowest of 11 observations.

Use the generation-zero JSONL exports from shards 0, 1 and 19 and install the two wheels in separate environments with the same Python version. The driver requires Python 3.11+, PyArrow and VeriMath. It checks source and baseline hashes before comparing decisions and checks the output hash after every timed run. [Dataset preparation](openr1-import.md#reproduce) · [Shard 19](openr1-import.md#held-out-shard) · [RC29 wheels](https://github.com/hsreika/VeriMath/actions/runs/46888801169) · [Benchmark driver](answer_headings.py)

~~~sh
python benchmarks/answer_headings.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC29_PYTHON --candidate-python PATH_TO_RC30_PYTHON --output local-headings.json
~~~
