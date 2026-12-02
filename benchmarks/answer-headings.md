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

## Inline declarations in RC37

With B as the key, both public RC33 and RC36 gave full credit to the response below. RC37 returns `inconclusive` in completion mode. An explicit choice after a calculation such as `The sum is 4. Therefore, the correct answer is B.` can still earn credit. [Regression cases](../tests/test_choice_sentences.py) · [Terminal recording](../examples/choice-sentences.cast)

~~~text
I solved it. The correct answer is A.
Final answer: B
~~~

| OpenR1 shard | Responses | Newly graded choices | Earlier decisions sent to review |
| --- | ---: | ---: | ---: |
| 0 | 11,257 | 8 | 12 |
| 1 | 11,257 | 15 | 19 |
| 19 | 11,256 | 17 | 13 |

An independent terminal-label reader confirmed that all 40 newly graded responses selected their supplied key. Replacing the key with a different valid letter yielded 40 rejections. Adding an earlier conflicting declaration yielded 40 abstentions. The latter two checks use generated controls. The label check compares the submission with its supplied key. Verifying the worked solution requires a separate mathematical review. [Results and affected row numbers](choice-sentences-results.json)

Of the 44 decisions sent to review, 42 had previously earned credit and two had been graded wrong. They include repeated matching choices and responses that stated a calculation in prose before boxing an option. For example, shard 1 line 532 stated D and later boxed D. The stricter rule therefore costs some valid grades. Five other undecided rows changed diagnostics. The remaining 33,681 verdict records were byte-identical.

The four-worker CLI ran through all 33,770 responses in a median of **820.50 ms on RC36** and **835.34 ms on RC37** on Windows 11 x64 with a Ryzen 7 7840HS, CPython 3.12.16 and Rust 1.100.1 release builds. Each sweep starts one CLI per shard, reads the same pinned JSONL files and writes all verdicts. The driver alternates engine order over seven measured sweeps following warm-up. OS file caches can persist. [Benchmark driver](choice_sentences.py) · [Input preparation](parallel-jsonl.md)

~~~sh
python benchmarks/choice_sentences.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python PATH_TO_RC36_PYTHON --candidate-python PATH_TO_RC37_PYTHON --output choice-results.json
~~~
