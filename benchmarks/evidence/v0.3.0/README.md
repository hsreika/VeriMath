# VeriMath v0.3.0 release evaluation

[Engine 99827cb](https://github.com/hsreika/VeriMath/commit/99827cb7347da05bd5eb0bbdf090a7d83141ae23) decided **228,399 of 456,559 generations (50.0262%)** on OpenR1-Math-220k. This clears the full-corpus threshold by 119 decisions. The held-out partition alone remains below 50%. Coverage measures how often the engine reaches a decision. It does not estimate accuracy.

## Coverage

| Partition | Generations | v0.2.0 | c898c99 | 99827cb | Coverage at 99827cb |
| --- | ---: | ---: | ---: | ---: | ---: |
| Development | 440,433 | 218,775 | 220,250 | 221,098 | 50.2001% |
| Held out | 16,126 | 7,198 | 7,260 | 7,301 | 45.2747% |
| All | 456,559 | 225,973 | 227,510 | 228,399 | 50.0262% |

The 223,491 equivalent and 4,908 non-equivalent verdicts count as decisions. All 228,160 remaining responses stay in the denominator. They include 120,135 unsupported expressions, 95,294 inconclusive comparisons, 11,526 parse failures and 1,205 resource limits. The limit count increased by 12 from v0.2.0.

The [source and environment record](pin.json) identifies the revision selected before evaluation. The [20-shard manifest](../../openr1-v010-shards.json) covers all 225,129 questions from `all/train` at dataset revision `e4e141ec9dea9f8326f4d347be56105859b2bd68`. The split had 182,988 normalized development prompts and 7,885 normalized held-out prompts with zero overlap. Its held-out SHA-256 was `c473ae89fa65f5c22e378bb3818beab47d78a63517bf4ceffffa9dd977cff022`. This partition has been evaluated at earlier checkpoints. It is not a fresh blind sample.

## What changed

- Compared with v0.2.0, 2,437 reviews became decisions and 11 earlier matches returned to review. No decision reversed. Another 14,857 responses changed review categories. The public baseline reproduced all 20 [published verdict digests](../v0.2.0/openr1-v020-replay.json).
- Compared with c898c99, 848 development and 41 held-out reviews became decisions. There were no withdrawals or reversals. The gains came from explicit option conclusions, two-term expressions in `i` and literal ratios.
- Independent checks covered all 2,345 development cases that gained or lost a decision since v0.2.0. The original and counterfactual checks passed in both worker/cache configurations (13,774 checks per configuration).
- The [held-out audit](heldout-audit-summary.json) checked all 103 added comparisons across 88 questions against the supplied keys, including 62 previously reviewed comparisons. The 41 additions since c898c99 comprised 31 choices, eight complex-number identities and two ratios. A wording ambiguity and a malformed distractor limit what can be concluded about the underlying questions.
- Among definitive verdicts, 1,142 matches disagreed with a negative upstream flag and 20 differences disagreed with a positive flag. These are disagreements with dataset labels. Estimating false acceptance or rejection across the corpus would require independent ground truth.

[Counts and performance](summary.json) · [Status transitions](transitions.json) · [Full replay with verdict digests](openr1-full.json)

## Performance and correctness

The same Windows 11 host (Ryzen 7 7840HS, CPython 3.12.16) ran four full passes in baseline, candidate, candidate, baseline order. Each used a single worker on logical CPU 4 with default caching. The table gives the median of the two pass statistics for each engine. Throughput and latency time individual verification calls and exclude dataset reads and digest construction. All verdict and diagnostic digests matched the respective reference, including an additional uncached candidate pass.

| Measure | v0.2.0 | 99827cb |
| --- | ---: | ---: |
| Verifications/s | 31,749 | 39,026 |
| Median latency | 22.30 µs | 20.50 µs |
| p95 | 77.35 µs | 58.30 µs |
| p99 | 142.0 µs | 90.4 µs |
| Full process peak working set | 336.25 MiB | 381.23 MiB |

Throughput rose 22.9% on this host. Full-process peak memory rose 13.4%, including the Arrow reader, timing samples and hashing. In a separate streaming replay with the reader in a parent process, worker peaks were 27.87 and 28.11 MiB respectively. This experiment does not establish the cause of the full-process increase. Two passes per engine on one machine cannot establish a general speedup.

The [seven-round comparison](comparison.json) covers a small synthetic contract, with 32/32 labelled cases correct for VeriMath and 24/32 for Math-Verify 0.9.0. Other engines have narrower eligible subsets. The separate [release workloads](workloads.json) measure scalar, expanded and completion inputs. Neither benchmark measures OpenR1 accuracy.

## Compatibility and reproduction

Rust, Python, JavaScript and CLI users keep the three-way decision contract. Some previously accepted choice labels now require review when the surrounding text is ambiguous. [Answer semantics](../../../docs/semantics.md) describe the bounded mathematical domains and extraction rules. The [OpenR1 adapter](../../../docs/openr1.md) can use explicit rubrics or opt-in answer type inference. The evaluation used the existing default protocol without extra inference or a fallback.

Use the [benchmark setup](../../README.md) and the toolchain in the source record. Run from the pinned checkout with a release build installed, the verified shards in `data` and an isolated public v0.2.0 interpreter at `PUBLIC_PYTHON`. Keep the generated review stream private.

```sh
python benchmarks/openr1_full.py data --output replay.json
python benchmarks/openr1_compare.py data --baseline-python PUBLIC_PYTHON --baseline-report benchmarks/evidence/v0.2.0/openr1-v020-replay.json --review development-changes.jsonl --output transitions.json
python benchmarks/release_workloads.py data PUBLIC_PYTHON workloads.json
python benchmarks/run.py --check-contract --rounds 7 --output comparison.json
```

The pinned checkout still reported package version 0.2.0. Use the source SHA and native binary digests to distinguish builds. A clean Windows v0.3.0 wheel reproduced the complete evaluation, including all 20 verdict digests and both partition totals. Only package metadata and elapsed times differed in the replay reports. Two builds with the same source timestamp produced identical wheels. The local candidate also passed 950 labelled fixtures per Python and Rust CLI, 11 Node tests, and 1,282 WASM comparisons in each of Chromium, Firefox and WebKit. These checks do not cover unbuilt release platforms.
