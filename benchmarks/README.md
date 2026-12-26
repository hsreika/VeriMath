# VeriMath benchmark suites

Use the same inputs, engine configuration and decision contract for each comparison. A definitive decision measures coverage. Agreement with a dataset label needs a separate source review before it can support a correctness claim.

| Question | Run from the repository root |
| --- | --- |
| Do labelled equivalents, differences and abstentions keep their verdicts? | `python benchmarks/suite.py correctness` |
| Does a change affect one mathematical domain? | `python benchmarks/suite.py correctness --group algebra --rust` |
| How do engines compare on the same authored fixtures? | `python benchmarks/suite.py compare --engine verimath --engine fraction --rounds 7` |
| What are the coverage and abstention counts on all OpenR1 generations? | `python benchmarks/suite.py replay PATH_TO_20_SHARDS` |
| How do latency, throughput and memory change on full responses? | `python benchmarks/suite.py performance PATH_TO_20_SHARDS BASELINE_PYTHON` |
| Does a real adapter still work? | `python benchmarks/suite.py integration trl`. Other suites cover `datasets`, `lm-eval` and `verl`. |

Install the checkout's wheel for correctness tests. The comparison suite requires psutil and the engines selected on the command line. Install the [pinned competitor packages](https://github.com/hsreika/VeriMath/blob/main/benchmarks/requirements.txt) for the full comparison. OpenR1 replay needs Python 3.11 or later and PyArrow. Full-response timing also requires psutil in both interpreter environments. Install the dependencies for the specific adapter when running an integration. [Development setup](../CONTRIBUTING.md) · [Integration setup](../docs/integrations.md)

## Inputs and methods

- **Correctness.** The shared runner uses the same JSONL cases through the installed Python CLI and, with `--rust`, the checkout's Rust CLI. Use `algebra`, `functions`, `structures`, `measurement` or `grading` to select a group. Extend an existing corpus with a positive case, a near miss and a meaningful abstention. Independent mathematical checks belong in the relevant contract or oracle tests.
- **Performance and competitors.** The comparison driver isolates engines in subprocesses and records versions, warmup, sample counts, verdict discrepancies and timing distributions. The workload driver interleaves two interpreters on identical inputs. Peak working set is platform dependent. Preserve raw samples and input hashes for any published timing.
- **Dataset replay.** Verify the checksums of all 20 input shards. The evaluation partition uses normalized prompts from shard 18 that occur in no other shard. Preserve this partition during development. To compare two engines use `openr1_compare.py` with explicit baseline interpreter, report, local review path and output path. Inspect changed verdicts independently before interpreting label agreement. [Pinned input manifest](openr1-v010-shards.json)
- **Integrations.** Adapter tests use concrete datasets, fixtures or a real training step. The TRL suite runs a CPU optimizer step and checks advantages and weight changes. Pass adapter flags after its name, for example `integration trl --box-key single`. The optional OpenR1 Datasets field study uses shared reviewed rows and original question-level labels. [Runnable workflows](../examples/README.md)

## Development comparisons

To isolate the four synthetic cases in the expanded workload, run `python benchmarks/release_workloads.py . path/to/baseline/python .tools/profile.json --profile-expanded --cpu 4`. Choose an available logical CPU or omit `--cpu` on platforms without processor affinity. This mode reads no dataset. Install psutil in both environments. The driver interleaves eight processes per build and measures the mixture and its individual angle, logarithm, set and line cases. Each process warms up once and times 30 passes of 300 pairs with default caching and again with the reference cache disabled. Compare median calls per second, latency percentiles and verdict counts for each case separately. These repeated inputs measure specific parser and cache paths. They cannot predict full-response throughput.

Use both the published wheel and a checkout build in separate environments with PyArrow installed. Run from the repository root. Both interpreters exclude held-out prompts before grading. Original shard, row and generation coordinates are preserved even when only part of a batch is selected.

~~~sh
python benchmarks/openr1_compare.py data --development-only --baseline-python PUBLIC_PYTHON --baseline-report benchmarks/evidence/v0.2.0/openr1-v020-replay.json --review .tools/review.jsonl --output .tools/dev-report.json
~~~

The review file contains source text. Keep it local. Inspect every change involving a definitive decision independently, including withdrawals. Count review-to-review changes separately. Reserve a full comparison for a pinned revision. Additional author rubrics change the evaluation protocol. Exercise those separately with the authored Parquet cases in `tests/test_openr1.py`, which cover two submissions per question, missing fields and conflicting settings.

## Results and reproduction

The [native rational study](evidence/native-rationals/README.md) compares two development revisions on the same OpenR1 development inputs. It includes exact arithmetic checks, direct Blood measurements, allocation counts and a [reproduction guide](evidence/native-rationals/reproduce.md). The results apply to these revisions and workloads.

The suite writes measurement reports into a new ignored `.tools/benchmarks/` directory for each run. Keep explorations, changed development rows and validation captures local or in CI artifacts. For a release, promote selected aggregate results, their method, dependency versions, source revisions and verification instructions into `evidence/vX.Y.Z/`. Use a new directory for new measurements.

The [v0.3.0 release evaluation](evidence/v0.3.0/README.md) reports coverage, verdict transitions, independent checks and performance against v0.2.0. Historical studies retain their original programs, manifests, results and CLI arguments together at a permanent Git revision. [v0.2.0 release evidence](evidence/v0.2.0/README.md) · [Research history and reproduction](../docs/research-history.md)
