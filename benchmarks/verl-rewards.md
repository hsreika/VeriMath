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

## Several accepted answers

The public RC51 wheel and the updated callback graded two archived OpenR1 solutions to the same geometry question through veRL’s CPU reward manager. The supplied key was 22 cm². Exact enumeration also gives 94 cm². The model responses submitted 22 and 94 respectively. With only the supplied key, their rewards were 1 and 0. With both keys, each earned 1 and the manager reported reference positions 1 and 2. [Geometry and derivation](metric-area.md#a-single-key-misses-a-possible-area) · [Versions, response hashes and numerical results](verl-alternatives-windows.json)

In a separate CPU policy test, the three fixed submissions to the area question were 22, 94 and 23 cm². With the single key, the response of 94 had a group-centered advantage of −⅓. With both valid keys, its advantage became +⅓. The test loaded the rubrics from Parquet, ran veRL’s GRPO estimator and checked that one optimizer step changed the parameters in each configuration. Both runs used the same model seed and fixed response text. Two local Ray workers also preserved the selected key indices across a mixed batch and propagated a malformed second key despite a matching first key. [Recorded training steps and replay](../examples/verl-alternatives.cast) · [Use the callback](../docs/verl.md#give-credit-for-any-accepted-answer)

| DROP keys available to the manager | Held-out annotations earning credit | Different | Median per 243 submissions |
| --- | ---: | ---: | ---: |
| Original key | 4,778 | 795 | 1,102 ms |
| All earlier numerical annotations | 5,022 | 551 | 1,114 ms |

For each of 5,573 eligible DROP development questions, the final numeric annotation served as the submission. An independent exact fraction check supplied the expected reward and first matching position. Both configurations reproduced every expected result and placed each nonzero reward on the final response token. The additional 244 matches measure agreement among annotators. Some annotations themselves disagree with the passage. [Dataset, license and passage checks](accepted-answers.md#four-checks-against-the-passages)

The timings cover one in-process veRL manager on Windows 11, AMD Ryzen 7 7840HS, using a local ByT5 tokenizer and one Torch intra-op thread. Every 23rd eligible question in source order supplied the 243-row timing sample. Each configuration ran one warm-up and nine timed passes with alternating order. Timing includes slicing the prepared batch, decoding, grading and building the reward tensor. File reads, encoding, model inference, Ray transport and result checks are outside those times. [Driver](verl_alternatives.py)

With the veRL CPU environment and the two source files linked above, run this from the repository root.

~~~sh
python benchmarks/verl_alternatives.py drop_dataset_dev.json shard-0.parquet --output results.json
~~~

## Grading token-limited generations

SmolLM2-135M-Instruct sampled six replies to each of four arithmetic questions on three seeds. Each seed ran twice from the same initial model, with a one-token or eight-token budget. All 72 one-token replies exactly matched the first token of their longer counterparts. For `2 + 9`, one prefix was `1` and the completed reply was `11`. Another question elicited a first token of `5` followed by an unfinished follow-up question. The text-only callback awarded credit to that first token. [Raw token IDs, replies, verdicts and weights digest](verl-generated-results.json) · [Terminal recording](../examples/verl-eos.cast)

| Budget | Policy | Matched | Different | Ungraded | Samples with a nonzero training advantage |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 token | Text only | 9 | 58 | 5 | 35 |
| 1 token | Require EOS | 0 | 0 | 72 | 0 |
| 8 tokens | Text only | 9 | 58 | 5 | 39 |
| 8 tokens | Require EOS | 9 | 58 | 5 | 39 |

At the one-token budget the ordinary policy changed a query-projection weight on all three seeds. The EOS-aware policy skipped all three updates. At eight tokens, 71 of the 72 responses reached EOS. Both policies produced a nonzero update on every seed. Every plain integer verdict was checked against the arithmetic key. For every group, the advantages entering veRL’s clipped policy loss were checked against the independently calculated mean of graded replies.

This is a single-process CUDA experiment with Transformers generation, veRL’s configured reward managers, GRPO advantage calculation, policy loss and optimizer. It measures one update on sampled answers. Distributed rollout servers, an FSDP training worker, multi-node placement and improvement on held-out questions remain unverified.

The recorded run used Windows 11 x64, an RTX 4060 Laptop GPU, driver 621.40, CPython 3.12.16, PyTorch 2.11.0+cu128, Transformers 5.9.0, veRL 0.9.1 and VeriMath RC54. The model ran in float32. Only the last attention query projection was trainable. Each policy update started from the sampling weights. The largest PyTorch peak allocation was 1.182 GiB. At eight tokens, grading a 24-response batch took a median 6.21 ms for text only and 6.97 ms with the EOS check. These medians cover three seeds in fixed policy order, with no separate warm-up. Grading excludes generation and the optimizer step.

Use the veRL dependencies in the guide, a CUDA-enabled PyTorch build for GPU runs and the pinned local snapshot. Run from the repository root with `--device cpu` for a CPU comparison. [veRL setup](../docs/verl.md#run-the-cpu-check) · [Model revision](https://huggingface.co/HuggingFaceTB/SmolLM2-135M-Instruct/tree/12fd25f77366fa6b3b4b768ec3050bf629380bac)

~~~sh
python examples/verl_generated_step.py --model-dir /path/to/SmolLM2-135M-Instruct --device cuda --seeds 43 44 45 --output results.json
~~~
