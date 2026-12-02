# veRL rewards on 24 reviewed OpenR1 answers

The public RC14 wheel agreed with all 12 reviewed matches and all 12 reviewed mismatches through veRL 0.9.1’s CPU reward manager. The median for one batch was **73.05 ms** with token decoding and reward tensor assembly. Running the same configured callback on the 24 decoded strings took **0.69 ms**. The full path processed 194,150 GPT-2 response tokens. [Seven measured trials](verl-rewards-windows.json) · [Terminal recording](../examples/verl-rewards.cast)

| Timed operation | Median per 24 responses | Range |
| --- | ---: | ---: |
| Invoke the configured callback sequentially on the original strings | 0.686 ms | 0.530–0.771 ms |
| Run the naive manager concurrently on 24 tensor slices and assemble the CPU reward tensor | 73.046 ms | 62.511–75.424 ms |

The sample reuses the integer benchmark’s 24 labelled responses. The driver validates the shard hash, the identity of each reviewed generation and the tokenizer hash. It checks decoding against every original string before timing. Each trial compares every score with its label and checks that nonzero rewards occupy the final valid token. The five withheld multipart or choice rows in the earlier review are outside this sample. Its balanced labels measure agreement on these inputs. [Row identities and labels](openr1-integers.json) · [Selection and limits](rc6.md)

The measurement used Windows 11 x64, an AMD Ryzen 7 7840HS, CPython 3.12.16, and CPU PyTorch 2.11.0 with one intra-op thread. Both paths used the same loaded callback after a warm-up. Seven measured trials alternated order. The manager time includes batch slicing, Python scheduling, concurrent token decoding, grading and tensor assembly. Input encoding, process startup, Ray transport and model generation fall outside both timers. A deployment’s tokenizer, answer lengths and worker settings affect these numbers.

## Reproduce the measurement

Follow the CPU setup in the integration guide. Download the pinned shard and GPT-2 tokenizer to `shard.parquet` and `tokenizer.json`. From the repository root, run the command below. veRL installs PyArrow as a dependency. [CPU setup](../docs/verl.md#run-the-cpu-check) · [Pinned OpenR1 shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Pinned tokenizer](https://huggingface.co/openai-community/gpt2/resolve/607a30d783dfa663caf39e06633721c8d4cfcd7e/tokenizer.json)

~~~sh
python benchmarks/verl_rewards.py shard.parquet tokenizer.json --output local-results.json
~~~

The companion smoke test also covers a candidate the verifier cannot grade. It checks how the manager propagates an invalid answer key and an exhausted arithmetic budget under a numeric fallback policy. [Smoke test](../examples/verl_cpu_smoke.py)

## Mixed rubrics

One veRL reward manager graded **169 original OpenR1 responses with 13 different rubrics** from their per-question answer keys. A reference setup routed each response to a manager configured for that rubric. Both paths returned identical ordered scores, statuses and decision flags. All 133 matches and two mismatches agreed with the independent labels. There were 31 inconclusive and three unsupported responses. The workload is a selected sample of quantities, choices, tuples, sets, intervals and an approximation. [Selection and independent labels](mixed-rewards.md#field-evaluation) · [Raw results](verl-mixed-windows.json)

| Configuration | Median per 169 responses | Range over seven sweeps |
| --- | ---: | ---: |
| One manager reading each answer key | 158.30 ms | 155.40–166.90 ms |
| Route prepared in advance to 13 fixed managers | 159.25 ms | 154.31–169.36 ms |

Both paths ran veRL 0.9.1 with the public RC33 wheel on a Windows 11 Ryzen 7 7840HS. They decoded the same 553,776 response tokens in batches of up to eight and assembled terminal-token rewards. The timer excludes input tokenization, policy routing setup and correctness checks. After one warm-up, the driver alternated the order across seven measured sweeps. The ranges overlap. The practical gain is that the caller can keep mixed questions in their original order and configure a single manager. [Driver](verl_mixed_rewards.py) · [Recording](../examples/verl-mixed.cast)

To repeat the measurement, use both pinned shards from the mixed-rubric evaluation, the GPT-2 tokenizer linked above and the CPU environment in the veRL guide. The policy-step example separately loads a two-question Parquet dataset and checks one real parameter update with six fixed responses. It uses veRL's estimator, actor loss and optimizer builder in one process. Distributed actor training and model generation remain untested by that example. [CPU setup and policy step](../docs/verl.md#train-on-questions-with-different-grading-rules)

~~~sh
python benchmarks/verl_mixed_rewards.py shard0.parquet shard1.parquet tokenizer.json --output mixed-results.json
~~~
