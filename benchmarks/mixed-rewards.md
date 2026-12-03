# Per-question rubrics in a training batch

A duration question can require a unit while a multiple-choice question expects a letter. The fixed-policy callback ignores extra trainer columns. For a bare `45` against a key of `45`, it awards 1.0 even when a dataset column says that a label is required. The RC17 callback reads each question’s settings. On this row it returns `None`, and on a submission of `3/4 h` it awards 1.0. [Executable example](../docs/python.md#training-on-mixed-question-types) · [Terminal recording](../examples/mixed-rewards.cast)

## Field evaluation

We replayed 169 complete OpenR1 responses with 13 distinct rubrics. The sample combines the 76 previously reviewed tuple, set and interval responses, 28 question-declared quantities, and the trapezoidal approximation whose prompt specifies an error bound of 0.01. From each of the two pinned shards we added the first 32 first-generation responses whose question declares a choice alphabet and whose final selection the independent label reader can identify. The script checks both shard hashes. It shuffles the combined rows with seed 317 before scoring. [Answer-type review](answer-types.md) · [Choice label selection](choices.md) · [Quantity sample](units.md) · [Approximation and independent arithmetic](absolute-tolerance.md)

The JSONL CLI, Python scalar loop and both mixed-callback configurations returned the same ordered scores. There were **133 matches, two differences and 34 abstentions**. All 135 decisions agreed with the recorded answer labels or independent calculations against the supplied keys. This workload measures consistency across interfaces on selected mathematical forms. Each verifier uses the same Rust grading kernel. The labels supply a separate check on its decisions. [Driver](mixed_rewards.py) · [Input identities, digests and raw timings](mixed-rewards-results.json)

## Latency per 169-response rollout

| Implementation | Median | 95th percentile |
| --- | ---: | ---: |
| Python loop using one preassigned verifier per row | 2.79 ms | 3.60 ms |
| Mixed callback, default single worker | 3.15 ms | 5.08 ms |
| Mixed callback, four workers per active rubric | 2.23 ms | 3.16 ms |

Windows 11 x64, Ryzen 7 7840HS, CPython 3.12.16, release-mode Rust build. After one warm-up we rotated the order of the three methods across 21 timed sweeps. Every timed sweep checked the full ordered score vector. The scalar loop received its preassigned verifiers outside the timer. The callback received TRL-shaped columns and included rubric lookup, batching, grading and restoring row order inside the timer. All three reused their reference caches. Dataset I/O, trainer startup and model execution are outside the timed region. On this host, the default callback cost 0.36 ms more per rollout than the preassigned loop. Four workers reduced the median by 0.56 ms relative to that loop. Scheduling, batch composition and the number of recurring policies affect this tradeoff.

## Trainer and reproduction

The installed release-mode wheel passed 90 Python tests and 78 executable documentation examples. One CPU-only optimizer step used two different prompts, each with three controlled completions. The trainer itself passed the dataset columns to the callback. The matched duration and choice received advantages of +0.5, the wrong dimension and wrong choice received −0.5, and the unlabelled duration and ambiguous choice received zero. The example checks the advantages passed to the loss and verifies the model weights changed. This checks integration and ordering over one step. [Trainer code](../examples/trl_cpu_smoke.py) · [TRL custom rewards](https://huggingface.co/docs/trl/grpo_trainer#using-a-custom-reward-function)

Use Python 3.12 and install the source checkout. Supply the two original pinned shards. The driver checks the input hashes and writes the measurements and ordered score hash. The trainer uses the pinned CPU environment in the contribution guide. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet) · [Trainer dependencies](../CONTRIBUTING.md)

~~~sh
python -m pip install . pyarrow==26.0.1
python benchmarks/mixed_rewards.py shard0.parquet shard1.parquet --output local-results.json
python -m examples.trl_cpu_smoke --mixed
~~~

## Training on model-generated replies

The public RC33 wheel graded replies sampled by Hugging Face's SmolLM2-135M-Instruct in the standard TRL generation path. Four short questions have numerical options and letter keys. For example, a question about one half offers A = 1/4 and B = 2/4. The optional callback accepts a letter alone or a letter followed by its verified numerical value. It requires the model's end-of-sequence token. Scores are 1 for the right selection, 0 for a different consistent selection and `None` for an ungraded reply. [Rubric and installation](../docs/python.md#train-on-generated-numeric-choices) · [Terminal recording](../examples/trl-generated.cast)

| Seed | Correct | Wrong | Ungraded | Of those, token limit | Trainer time | Grading time |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 43 | 2 | 9 | 13 | 12 | 6.922 s | 0.289 ms |
| 44 | 1 | 11 | 12 | 9 | 6.930 s | 0.137 ms |
| 45 | 1 | 6 | 17 | 14 | 7.124 s | 0.125 ms |

On these same 72 responses the standard completion-mode letter grader decided two. The numeric-option rubric retained both and decided another 28. A completed reply put the correct letter A in a heading and its value 12 on the next line. The single-line rubric left it ungraded. Across all three runs the trainer gave zero advantage to all 42 ungraded responses. Groups with only one observed score also gave zero advantage to their graded answers. All three runs changed the final layer's query weights. The replay test reads the original token IDs and compares the 72 scores against the observed single-line spellings built independently from each question's option table. Removing EOS withdrew all 30 decisions. Rotating the listed values withdrew all 28 decisions containing both a letter and a value. [All generated text, IDs, scores and advantages](trl-generated-results.json) · [Replay test](../tests/test_trl_numeric_choices.py)

Each trial starts from the same pretrained weights and uses one optimizer step, six samples per prompt and a 16-token limit. We used four CPU threads on a Ryzen 7 7840HS, Windows 11 x64 build 26200, CPython 3.12.16 and TRL 1.19.0. The 3,540,096 parameters in the final transformer block are trainable. The timer surrounds `trainer.train()` and includes sampling, grading and the optimizer update. Grading time covers the first callback on its 24 replies, including preparing its four option tables. Model loading, trainer construction and the subsequent letter-only comparison are outside both timers. The three trials ran sequentially with no separate timing warm-up. The median trainer time was 6.930 s. Four questions and one update establish that the training integration works. A learning-quality estimate would require held-out evaluation. [Model snapshot and Apache 2.0 license](https://huggingface.co/HuggingFaceTB/SmolLM2-135M-Instruct/tree/12fd25f77366fa6b3b4b768ec3050bf629380bac)

~~~sh
python examples/trl_generated_step.py --seeds 43 44 45 --output local-generated-results.json
~~~

## Training on one laptop GPU

The public RC51 wheel graded SmolLM2’s own replies during six TRL training runs. We ran the same four questions on a four-thread Ryzen 7 7840HS and on an RTX 4060 Laptop GPU. Both used the same Windows environment, model weights, 24-reply batch size and 16-token limit. Each trial reset the model, sampled six replies per question and updated its last transformer block once. [Model and rubric](#training-on-model-generated-replies) · [Installation and commands](../docs/python.md#train-on-generated-numeric-choices)

| Seed | CPU trainer | GPU trainer | GPU grading | GPU correct / wrong / ungraded | GPU peak allocation |
| --- | ---: | ---: | ---: | --- | ---: |
| 43 | 7.356 s | 1.301 s | 0.428 ms | 3 / 3 / 18 | 2.758 GiB |
| 44 | 7.067 s | 0.986 s | 0.172 ms | 2 / 6 / 16 | 2.759 GiB |
| 45 | 7.190 s | 0.990 s | 0.198 ms | 1 / 9 / 14 | 2.756 GiB |

Median time for the training step was 7.190 s on CPU and 0.990 s on GPU. The GPU accelerated model execution. VeriMath graded on the CPU in both configurations. The devices sampled different replies, including at the same seed. These timings describe this training workload. They include checking the advantages and exclude model loading, trainer construction and downloads.

All 144 advantages entering the loss agreed with an independent calculation from the scores. An ungraded reply received zero advantage and was excluded from its question’s mean. For example, one GPU batch on seed 45 contained both `A. 12` and `B. 7` for “What is 3 times 4?” Their advantages were +0.5 and −0.5. The tracked query weight changed in all six trials. The sample establishes that the rewards reach a real update. Measuring learning quality requires held-out questions and longer training. [Replies, token IDs and measurements](trl-device-results.json) · [Independent rubric replay](../tests/test_trl_numeric_choices.py) · [Terminal recording](../examples/trl-cuda.cast)

The recorded run used CPython 3.12.16, PyTorch 2.11.0+cu128, NVIDIA driver 621.40, Transformers 5.25.0 and TRL 1.19.0. Each device ran three seeds sequentially in a fresh process without a separate warm-up. The timer surrounded `trainer.train()` with CUDA synchronization at both boundaries on GPU. Peak memory is PyTorch’s maximum allocated tensor memory during that call. The model was in float32. We disabled optional Hub kernels so both generation and training could run entirely from the saved snapshot.

## When two choices have the same value

A raffle question in AQuA asks how many of the 350 tickets numbered 101 through 450 have a hundreds digit of 2, expressed as a probability. The 100 tickets from 200 through 299 qualify. B gives the probability as `2/7` and C as `10/35`. The dataset key is C. Both selections earn credit with `score_by="value"`. [Callback and usage](../docs/python.md#train-on-generated-numeric-choices)

Of 97,975 AQuA rows, 50,552 had five options consisting entirely of supported numeric literals. In 231 of these tables, another letter had the same value as the key. In 37, at least two spellings differed. We constructed one completed selection per option and checked both policies against Python’s exact fractions or literal label equality. Across 252,760 selections, value grading credited 232 additional labels. The completion grader found no original rationale selecting an alternate label on those 231 rows. The stored numerical answer itself still needs review. For example, row 16,690 asks for the chance of drawing white from eight white and six black balls. B and E both represent the keyed value of 1/3, but the answer is C, 4/7. [Row numbers, timings and generated replies](numeric-choice-results.json) · [AQuA data and Apache 2.0 license, © 2017 Google Inc.](https://huggingface.co/datasets/deepmind/aqua_rat/blob/33301c6a050c96af81f63cad5562cb5363e88971/README.md)

We used four independently solved training rows to see how often this difference reached an optimizer step.

| Training row (zero-based) | Calculation | Accepted letters |
| ---: | --- | --- |
| 195 | Downstream speed is 20 + 7 = 27 km/h. | A, D |
| 2,644 | Raffle probability is 100/350 = 2/7. | B, C |
| 5,723 | One third of homes have termites. Three fifths of that group remain standing. Their share of all homes is 1/5. | B, E |
| 5,777 | Three of the six faces of a fair die are odd. | A, B |

Each policy received the same 72 SmolLM2-generated token sequences on the RTX 4060 Laptop GPU. Label grading awarded one correct answer and value grading awarded four. Both left 59 replies ungraded. On seed 43, two correct selections changed from 0 to 1. Each gained a training advantage of +0.5 and two wrong replies in the same groups moved to −0.5. The largest change to the tracked query weight went from zero to 0.00001001. On seed 44, the corrected selection was the only graded reply to its question, so subtracting its group mean gave it zero advantage. On seed 45 the policies agreed throughout. These were single-step runs with no held-out evaluation. [Terminal recording](../examples/numeric-choice-values.cast)

On Windows 11 x64 with a Ryzen 7 7840HS, CPython 3.12.16 and the public RC51 wheel, a sweep of the 1,155 selections covering the 231 repeated-value tables took 8.261 ms median by label and 8.519 ms by value. Each sweep issued one callback per table with five responses. The timer included option preparation and grading using the callback’s 32-table cache. We warmed up both policies once, alternated their order over seven timed sweeps and checked their outputs after each sweep. File reads and model execution were outside this timer.

To reproduce it, use the GPU training environment above with PyArrow 26.0.1 and the three pinned AQuA files. The first command checks the input hashes and writes the four original questions. The final command checks that both training runs generated identical replies and verifies their scores independently. [Pinned Parquet files](https://huggingface.co/datasets/deepmind/aqua_rat/tree/33301c6a050c96af81f63cad5562cb5363e88971/raw) · [Benchmark driver](numeric_choice_values.py)

~~~sh
python benchmarks/numeric_choice_values.py train.parquet validation.parquet test.parquet --questions-out questions.json
python examples/trl_generated_step.py --device cuda --questions questions.json --score-by label --seeds 43 44 45 --output label.json
python examples/trl_generated_step.py --device cuda --questions questions.json --score-by value --seeds 43 44 45 --output value.json
python benchmarks/numeric_choice_values.py train.parquet validation.parquet test.parquet --training label.json value.json --output results.json
~~~
