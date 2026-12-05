# Competitive validation · 2 December 2026

## Decision

Use exact scalar and single-variable polynomial identity, plus equivalence of affine predicates over the entire real line. The concrete gap was visible before implementation. The released Math-Verify accepted a false constant equation against a true one and rejected the reversal of an open interval. Its Windows timeout wrapper also failed on an ordinary integer. A general-purpose CAS would add substantial language and execution policy to the trusted grading path.

## Upstream checks

The [probe](check_upstream.py) records the actual verdict or exception beside a mathematical expectation. The [0.9.0 results](math-verify-0.9.0.json) and [main results](math-verify-main.json) agree for these checks. Both ran with CPython 3.12.16, latex2sympy2-extended 1.11.0 and SymPy 1.14.0. The main checkout identifies as package version 0.9.0 at commit [ba3d3aa](https://github.com/huggingface/Math-Verify/tree/ba3d3aaff23b3f4cac7a14672b4f6e293d97c98b). Numeric and relation probes use raised exceptions and disabled upstream timeouts. The Windows default-timeout probe uses the stock wrapper.

| Report | Observation | VeriMath decision |
| --- | --- | --- |
| [#102](https://github.com/huggingface/Math-Verify/issues/102) | Command-argument fraction shorthand failed against its braced equivalent. | Require braces. Pi and radicals are outside this fragment. |
| [#100](https://github.com/huggingface/Math-Verify/issues/100) | Swapping the sides of a disequality raised KeyError. | Compare the excluded point. |
| [#98](https://github.com/huggingface/Math-Verify/issues/98) | An absolute-value inequality failed against its equivalent open interval. | RC2 compares affine absolute values by their exact real solution sets. |
| [#96](https://github.com/huggingface/Math-Verify/issues/96) | A reversed affine chain returned false. | Intersect adjacent comparisons. |
| [#93](https://github.com/huggingface/Math-Verify/issues/93) | A redundant link raised ValueError. | The reported example appends the true proposition 3 < 5. The solution set stays the same. |
| [#87](https://github.com/huggingface/Math-Verify/issues/87) | A true equation matched a false equation. | Compare empty and full sets. Two false constant predicates do have the same solution set under this contract. |
| [#85](https://github.com/huggingface/Math-Verify/issues/85) | The punctuated fraction in the probe failed. | Accept final punctuation after a closed group inside math delimiters. Require a complete parse. |
| [#79](https://github.com/huggingface/Math-Verify/issues/79) | Default parsing of a delimited integer on Windows raised the reported pickling error. | Native cooperative deadlines work on this Windows host. |
| [#91](https://github.com/huggingface/Math-Verify/issues/91), [PR #92](https://github.com/huggingface/Math-Verify/pull/92) | The issue and PR were open. The change was unmerged. Its pinned head was timed on ordinary completions. Worst-case upstream behavior was not independently timed. | Use bounded linear scans for box extraction. |
| [veRL #8011](https://github.com/verl-project/verl/issues/8011) | Source inspection found a cached process pool and a general exception handler returning the initial numeric score. Worker-death behavior remains source-reviewed only. | Surface operational outcomes to the reward policy. [Inspected scoring implementation](https://github.com/verl-project/verl/blob/ad1bc16836ad07ac349598a1ae1ad26a6c8ada2f/verl/utils/reward_score/math_verify.py) |

## Reuse and overlap

| Project and snapshot | Evidence and engineering consequence |
| --- | --- |
| [Math-Verify](https://github.com/huggingface/Math-Verify/tree/ba3d3aaff23b3f4cac7a14672b4f6e293d97c98b), Apache-2.0 | Extraction priorities, parser caches, SymPy comparisons, platform-specific timeouts, boxed/strict/string tests and broad answer coverage. The release, main and PR head appear in the benchmark. The asymmetric grading and fallback rules make a drop-in compatibility claim inappropriate. |
| [MathHook](https://github.com/AhmedMashour/mathhook/tree/afb216335f59e87894db3d0b52d18559261ffdd2), Rust 0.2.0 / Python 0.1.4, MIT or Apache-2.0 | Broad CAS, educational solvers, parser and separate benchmark crate with binding-overhead workloads. Timed the released Windows Python parser, expansion and simplification on the exact scalar subset. The language accepts implicit products. Reuse would require an additional syntax policy and a way to charge each internal operation. |
| [TeXForm](https://texform.dev/docs), crate and Python 0.12.0, Apache-2.0 | The installed parser returns a document plus diagnostics and exposes group depth, unknown-command and abort-on-error settings. Default and compact normalization both retained sized parentheses on the OpenR1 sample. The compact path preserved all nine decisions with RC39 and cost 61 µs/pair versus 47 µs/pair for direct grading. [Experiment](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/sized-parentheses.md) · [Tests and source](https://github.com/texform-dev/texform/tree/432b98d623ccc8266e705732a55198889da75515) |
| [SymPy](https://github.com/sympy/sympy/tree/d0dd2fba7a0d2d2f200d9fc910399ffab9a73ff9), 1.14.0, BSD | Used its expansion and interval constructors for independent tests, and timed a direct trusted-fixture scalar baseline. Its parser and general simplification are unnecessary production dependencies here. |
| [BicMath Verify](https://docs.rs/bicmath-verify/0.1.1/bicmath_verify/), 0.1.1, MIT | Its published crate implements exact identity at supplied bindings and clearly labels finite-grid inequality checks. Grading a polynomial identity or an affine solution set over all reals requires a different decision procedure. Both projects reuse the Rust num crates. |
| [Symbolica](https://symbolica.io/docs/quick_start/), Rust 3.0.2 / Python 3.0.3 | Exact algebra, native kernels and benchmarks are relevant. The custom licensing and deployment terms rule out bundling it in this permissive candidate. [License](https://github.com/symbolica-dev/symbolica/blob/main/License.md) |
| [mathguard](https://pypi.org/project/mathguard/), 0.4.0, MIT | SymPy/Pint checks target calculations, units and claims. Its benchmark measures checking annotated exercises. Its output and workload differ from final-answer equivalence. [Benchmark](https://github.com/C0MaE/mathguard/tree/8baef39046bf78556d0f2e3a80e8b25b184652e0/benchmark) |
| [rlvr-docs](https://github.com/AbdelStark/rlvr-docs/tree/9c1eec26bd117ed4fedac7bd0d679688a58b5dcd), MIT | Its exact-match verifier extracts answers using formatting conventions and normalizes text. Useful integration context. |
| [verifier-error-budget](https://github.com/ethxin0011/verifier-error-budget/tree/9af941a48af5159aab612504c32e6dd9c7cae9de), MIT | Its audit separates categories and errors. Adopted separate outcome counts and authored new fixtures with mathematical justifications. |
| [TRL](https://huggingface.co/docs/trl/grpo_trainer), 1.19.0, Apache-2.0 | Custom rewards receive completions and dataset columns and can return a float or None per item. A CPU GRPO optimizer step exercised a mixed group. The trainer excluded the ungraded row from group centering and gave it zero advantage. |
| [veRL](https://github.com/verl-project/verl/tree/ad1bc16836ad07ac349598a1ae1ad26a6c8ada2f), 0.9.1, Apache-2.0 | The registered naive manager loads the file callback and assembles CPU reward tensors. Its default policy propagates an ungraded result. The run can opt into a numeric fallback for submissions. [Configuration and smoke test](../docs/verl.md) |
| [OpenEnv](https://github.com/openenv/OpenEnv/tree/82faba6a2a75a67d38a5fe3ee01c664848ad339c), openenv-core 0.3.0, BSD-3-Clause in repository | A host for RL environments with environment-level tests. A caller can use the Rust or Python API inline in an environment step. |

Registry versions refer to releases fetched on the audit date. Repository links point to inspected development snapshots where available. Source/test inventories and public trackers were sampled. External performance numbers from unrelated solver, transformation or training workloads are unsuitable for a numerical speed comparison.

## Evidence from research

Certified rewrites can expose errors even when the original gold answer passes. This motivated the coefficient, affine-chain and exact-cell metamorphic checks. [Xin, category-level audit](https://arxiv.org/abs/2609.01354)

Systematic verifier errors can alter training outcomes differently from independent noise. The example therefore gives the caller access to the original failure reason. [Egashira et al.](https://arxiv.org/abs/2605.02909)

Broader rule-based and learned verifiers face different reliability and coverage tradeoffs. This candidate measures both the decisions it makes and the inputs it leaves ungraded. The papers’ training results do not establish a training benefit for this engine. [Huang et al.](https://arxiv.org/abs/2505.22203) · [Xu et al., TinyV](https://arxiv.org/abs/2505.14625)

## Working name

GitHub already has unrelated projects using VeriMath, including [SIMOGroup/VeriMath](https://github.com/SIMOGroup/VeriMath) and [pscamillo/verimath](https://github.com/pscamillo/verimath). The exact-name [crates.io endpoint](https://crates.io/api/v1/crates/verimath), [PyPI endpoint](https://pypi.org/pypi/verimath/json) and [npm registry endpoint](https://registry.npmjs.org/verimath) returned 404. The repository, crate and Python import use a provisional local name. Registry observations confer no reservation or trademark clearance.
