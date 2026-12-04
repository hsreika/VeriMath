# Development state · 3 December 2026

## First stable release

The development-only reference audit tested whether an unrecognized key could supply its own variable declaration. The rule misgraded incomplete and nonunique answers in labelled controls. Three reviewed unit declarations correctly graded six previously unsupported model responses. [Reference audit](../benchmarks/openr1-reference-audit.md)

[v0.1.0 on GitHub](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0) contains 21 build artifacts, the release manifest and checksums. The JavaScript `inspect` API and offline checker give exact rational counterexamples for solution-set differences. The 204-case field check confirmed every returned point and ordinary verdict. [Stable release audit](release.md) · [Counterexample checks and timing](../benchmarks/membership-witness.md#javascript-and-the-browser-checker)

RC59 uses the name `verimath` on PyPI, npm and crates.io. Its Hugging Face Dataset adapter reads per-question rules. On 169 reviewed submissions, 108 previously ungraded answers received a decision and one rejected approximation earned credit under its declared tolerance. [Public packages](../CHANGELOG.md#010-rc59) · [Field replay and timings](../benchmarks/dataset-map.md#per-question-rules)

RC58 grades factorials on counting questions and withholds credit when a box marks only the factor after a factorial. On eight reviewed questions it accepted 14 submissions and rejected two. [Calculations, timing and recording](../benchmarks/factorial-counts.md)

RC58 is available for Python, the standalone CLI, Node.js and browsers. The release includes the three new recordings, reviewed grading examples and the Linux benchmark report. [Release downloads](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.58) · [Linux benchmark](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/benchmark.json)

RC58 grades cubic metric units. It matched 12 volume submissions from seven reviewed questions and left two option letters ungraded. The default OpenR1 replay reproduced all 68,505 earlier verdict records. [Independent calculations and recording](../benchmarks/metric-volume.md)

RC58 also supports an explicit review decision in labelled evaluation files. Exact grading reproduced 2,001 acceptances, 3,260 rejections and 15 requested reviews on GSM8K. [CLI usage](cli.md#expecting-human-review) · [Independent replay and recording](../benchmarks/check-labels.md#when-review-is-the-expected-decision)

RC57 adds slanted inequality signs and checks the endpoints on newly graded OpenR1 answers. The scalar benchmark can now run with a selected engine and report disagreements against the checkout’s labelled fixtures. [Field results](../benchmarks/slanted-relations.md) · [Benchmark suite](../benchmarks/README.md#run-the-benchmark-suite)

RC56 reads signed integer exponents. On 68,505 OpenR1 responses, it added four decisions and preserved all 33,411 earlier decisions. An independent ratio calculation also identified an incorrect AQuA choice key. [Calculations, performance and recording](../benchmarks/signed-powers.md)

The RC55 source build skips arithmetic on zero polynomial coefficients. It took 18.28 µs to grade a degree-32 difference of squares and reproduced RC54’s full verdict records on 68,505 OpenR1 responses. [Benchmark and recording](../benchmarks/literal-coefficients.md#cost-of-sparse-polynomial-products)

The optional veRL reward manager checks the last generated token before grading. On a laptop GPU it withheld all 72 one-token replies from three policy updates and preserved the 67 decisions on eight-token rollouts. [Training comparison and recording](../benchmarks/verl-rewards.md#grading-token-limited-generations)

RC54 can export all responses to each OpenR1 question. Across three shards it preserved the first-response verdict for all 33,770 questions and exported 34,735 additional attempts. In 1,760 questions a later attempt matched the stored key after the first had differed or gone ungraded. [Three-shard replay](../benchmarks/openr1-import.md#all-generations)

RC53 fixes a false grade in final-line mode when an example code block is left open. The native CLI, Python reward and browser bindings send the incomplete response to review. All final-line verdicts and diagnostics on 68,505 original OpenR1 responses matched public RC51. [Comparison and recording](../benchmarks/extraction.md#final-markers-inside-unfinished-examples)

The TRL numeric-choice example can award credit to either of two options with the same value. On four reviewed AQuA questions, this corrected three grades among 72 model-generated replies and changed the GPU training update on one of three seeds. It runs against the public RC51 wheel. [Questions, benchmark and recording](../benchmarks/mixed-rewards.md#when-two-choices-have-the-same-value)

The public RC51 wheel graded 72 model-generated replies during three single-GPU TRL training steps and another 72 during the CPU comparison. All 144 training advantages were checked. The GPU runs used at most 2.759 GiB of PyTorch tensor memory. [Timings, outputs and recording](../benchmarks/mixed-rewards.md#training-on-one-laptop-gpu)

RC52 fixes two conflicting-declaration cases that received full credit in the public RC51 wheel. On three OpenR1 shards the updated CLI reproduced all 33,770 original verdict records. The release review also measures RC51 against Math-Verify, MathHook, SymPy and a Python Decimal grader. [Results and recording](../benchmarks/rc51-comparison.md)

The veRL callback can grade a list of accepted answers using the public RC51 wheel. Both independently derived surface areas earned credit in the original OpenR1 responses. A CPU training step checked the change in advantage, and two local Ray workers retained the selected key positions. [Benchmark and recording](../benchmarks/verl-rewards.md#several-accepted-answers)

The Node JSON Lines example accepts a filename or reads standard input from an installed project. The Windows Node package, standalone CLI and three browser engines agreed on all 5,276 archived GSM8K responses. [Installed-package replay and recording](../benchmarks/node-gsm8k.md#installable-rc52-package) · [Browser results](../benchmarks/browser-grading.md#rc52-build-downloads)

The EleutherAI lm-eval task works with the public RC51 wheel. On 5,276 archived GSM8K responses, both VeriMath and the harness’s flexible filter credited 2,001 answers. VeriMath marked 15 for review. [Run the task and reproduce the comparison](lm-eval.md)

The RC51 standalone CLI can be packaged for Windows x64, Apple Silicon macOS and both Linux architectures served by the Python wheels. On Windows, a freshly extracted binary graded the 92-case contract and reproduced all 33,770 OpenR1 verdicts with an empty executable search path. [Download guide](rust.md#run-the-standalone-cli) · [Measurements and recording](../benchmarks/standalone-cli.md)

RC51 grades Hugging Face Dataset rows with lists of accepted answers. The standalone adapter brings the same workflow to public RC33. Both engines accepted the two valid box areas and agreed on the selected reference and diagnostic for all 5,573 numeric DROP rows. [Dataset guide](huggingface-datasets.md#grade-several-accepted-answers) · [Benchmark and recording](../benchmarks/dataset-map.md#several-accepted-answers)

RC50 adds an explicit counting rubric. It graded eight previously ungraded OpenR1 responses and preserved the default output on all 33,770 replayed records, including a matrix question that used binomial notation for a column vector. [Field review, timings and recording](../benchmarks/binomial-counts.md)

The public RC33 setup now covers pip requirements and shared uv projects. A clean checkout installs from the saved lock, and resolving from the configuration alone reproduces that lock. The installation check also loads a dependency from PyPI and checks a match, difference and abstention. [Setup guide](install.md) · [Benchmark and recording](../benchmarks/README.md#installing-in-a-shared-project)

RC49 accepts JSON Lines arrays of alternative keys in batch grading, explanations and label checks. On eight reviewed submissions, the label checker identified the reference responsible for each of four incorrect rewards. [CLI guide](cli.md#grading-several-accepted-answers) · [Replay and recording](../benchmarks/shared-candidate.md#grading-json-lines-files)

RC48 adds `Verifier.prepare_any` to Python and reuses prepared answers within training batches. The public API preserved all 5,276 GSM8K verdicts and identified the first matching numerical annotation on 5,573 DROP rows, including 244 later-key matches. [Python guide](python.md#reusing-several-accepted-answers) · [Benchmark and recording](../benchmarks/shared-candidate.md#reusing-a-questions-keys-in-rc48)

RC47 reuses a parsed submission across alternative references. On two long OpenR1 solutions, the median time with the two reviewed answers fell from 16.17 to 10.97 µs per response. A replay of 5,276 GSM8K responses preserved every selected index and diagnostic. [Measurements and recording](../benchmarks/shared-candidate.md)

RC46 passes list-valued TRL keys through a CPU optimizer step. Two original box-area responses can now earn credit under the written constraints. On 5,573 DROP questions the multi-key rule reproduced exact numeric membership for every held-out annotation. Four audited questions also illustrate the risk of treating all recorded numbers as approved answers. [Evaluation and recording](../benchmarks/accepted-answers.md)

RC45 grades metric areas. On 58 OpenR1 responses to questions that specified the unit, it made 53 exact comparisons with the supplied keys. One stored key omits a second area compatible with the written dimensions. [Evaluation, calculations and recording](../benchmarks/metric-area.md)

The standalone HTML checker and browser module run the Rust engine in Chromium, Firefox and WebKit. Each engine matched all verdicts and diagnostics from the native CLI on 5,276 archived responses. [Browser quick start](browser.md) · [Timings and recording](../benchmarks/browser-grading.md)

A review of all 26 disagreements in the 500-question rational sample found eight correct final answers that exact agreement with the stored key would reject. Eleven questions remain outside binary scoring. [Calculations, reviewed cases and recording](../benchmarks/rational-key-review.md)

Node RC44 ships typed question rubrics and an installable package. Its choice verdicts matched the native Python binding on 97,975 AQuA rationales. A malformed-Unicode completion that previously earned credit now returns a parse failure. [Results and recording](../benchmarks/node-rubrics.md)

Node.js and TypeScript callers can use the Rust grader in-process through a portable WebAssembly bundle. It supports four extraction policies. Its ordered decisions and diagnostics matched the native CLI on all 5,276 published GSM8K responses. [Node quick start](node.md) · [Benchmark and recording](../benchmarks/node-gsm8k.md)

The Python guide tests 23 standalone console examples against the public RC33 wheel and 27 against the RC43 source build. The quick-start notebook lets readers change the unit on a percentage question and rerun the grader. [Choose a rule](python.md#choose-a-grading-rule) · [Installation benchmark](../benchmarks/README.md#time-to-first-verdict)

RC43 compares degree and radian measures using exact π conversion. Requiring an explicit unit graded 83 of 144 degree-keyed OpenR1 responses. Four bare fractions of π illustrate the effect of the declared unit. [Field results, benchmark and recording](../benchmarks/angle-units.md)

A Polars example works with the public RC33 wheel to find repeated questions with conflicting reference values. The full AQuA scan surfaced nine groups. Independent review resolved eight groups, including eight incorrect source keys. [Runnable example, benchmark and recording](../benchmarks/choice-key-review.md)

RC42 grades 197 of 254 AQuA test rationales and 192 of 254 validation rationales. It fixes a false reward for conflicting choice lines and identifies 66,580 readable choices across the training split. An independent check of nine label disagreements found two incorrect source keys. [Cases, timing and recording](../benchmarks/choice-records.md)

RC41 adds a Hugging Face Datasets adapter. It preserved all 5,276 GSM8K grades and diagnostics and matched 105 of 254 annotated AQuA final choices, with 149 abstentions. A saved grade is recomputed after an engine upgrade. [Integration](huggingface-datasets.md) · [Timing, controls and recording](../benchmarks/dataset-map.md)

RC40 checks a grading policy against independently labelled responses before training. On 5,276 archived GSM8K responses it identified 85 false rewards introduced by a one-unit tolerance. A four-row OpenR1 check passes after repairing two reference keys. [Results, timings and recording](../benchmarks/check-labels.md)

RC39 recognizes TeX-sized parentheses in arithmetic and one-variable algebra. Replaying 33,770 OpenR1 responses produced seven new reference matches and two exact differences. Both differences exposed a problem with using the supplied key for an exact reward. [Field review, parser comparison and recording](../benchmarks/sized-parentheses.md)

A public RC33 training example now samples SmolLM2's own answers through TRL. Its numeric-option callback decided 30 of 72 replies, and the check matched all 72 advantages entering three CPU optimizer steps. [Outcomes, timings and recording](../benchmarks/mixed-rewards.md#training-on-model-generated-replies)

RC38 accepts factored one-variable polynomials. It recovered 11 independently confirmed equivalences across 33,770 original OpenR1 responses. In Khan Academy’s 144-pair algebra suite it decided 39, including one difference in numerical tolerance. [Coverage, timings and recording](../benchmarks/literal-coefficients.md#factored-polynomials)

RC37 fixes a case where an earlier choice declaration inside a paragraph was ignored and a conflicting later choice earned full credit. Across 33,770 original responses it recovered 40 labelled choices and sent 44 earlier decisions to review, including repeated answers. [Cases, timings and recording](../benchmarks/answer-headings.md#inline-declarations-in-rc37)

The veRL callback can now read each question's rubric from its Parquet answer key. A CPU integration check feeds six rewards into veRL's GRPO estimator, clipped policy loss and optimizer, and verifies the model update. [Training example](verl.md#train-on-questions-with-different-grading-rules)

Contributors can rebuild the checkout and run its Python tests with one command. The contributor guide includes a recording of a native diagnostic edit reaching both Python CLI entry points. [Run the tests](../CONTRIBUTING.md#run-the-tests-from-a-checkout)

RC36 grades explicit approximate submissions under a positive absolute tolerance. On the 32 μ-MATH responses it accepts nine, rejects five and abstains on eighteen using certified reference bounds. [Field comparison and recording](../benchmarks/mu-math.md#recognizing-approximate-submissions)

The public RC33 wheel can grade against certified rational bounds using two prepared references. On 32 original μ-MATH responses, it decided nine and abstained on 23. The independent numeric review identified four differences from the published solution labels. [Example and benchmark](../benchmarks/mu-math.md)

RC35 combines mixed-number notation with numeric rubrics. The pump key grades directly against minutes, and the percentage rubric handles an original mixed-number percentage inside a final box. [Coverage, controls and recording](../benchmarks/mixed-quantities.md)

RC34 adds opt-in mixed-number grading. On 118 complete OpenR1 submissions, the grader agreed with the independent fraction reader on 41 matches and one difference and abstained on the remaining 76. [Benchmark and terminal recording](../benchmarks/mixed-numbers.md)

## Current release

RC51 is the public GitHub prerelease. All 24 jobs passed on the tagged commit. Anonymous downloads of all four CLI archives and 12 Python wheels matched their CI checksums. The Windows downloads reproduced every recorded verdict on 33,770 OpenR1 responses. The release includes the benchmark recording and a four-question dataset. [Release downloads](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.51) · [Platform checks](https://github.com/hsreika/VeriMath/actions/runs/47006095723) · [Node and browser checks](https://github.com/hsreika/VeriMath/actions/runs/47006095731)

## Earlier public builds

RC33 was published with 12 Python wheels. All 18 hosted checks passed on the tagged commit. Anonymous downloads of the 12 wheels matched their CI checksums. Fresh public Windows installs on CPython 3.10, 3.14t, 3.15 and 3.15t each reproduced all 5,276 archived GSM8K verdicts and diagnostics. [Release, wheels and recording](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.33) · [Tagged commit CI](https://github.com/hsreika/VeriMath/actions/runs/46905108789)

RC33 adds wheels for free-threaded CPython 3.14 and 3.15. Tests cover concurrent list replacement, shared prepared keys, cache eviction, diagnostics and witness generation. [Compatibility checks, measurements and recording](../benchmarks/free-threaded.md)

RC32 exposes bounded streaming for Python datasets. The general iterator and both TRL reward callbacks share native batch admission logic. [Python guide](python.md#grading-a-stream-of-pairs) · [Recorded benchmark](../benchmarks/stream.md)

RC31 adds opt-in GSM8K grading in Rust, Python, JSONL, TRL and Inspect AI. It matched 5,261 published final-answer labels, abstained on 15 malformed or unmarked submissions, and preserved RC30’s existing verdicts on 33,770 OpenR1 responses. [Independent checks, timings and recording](../benchmarks/gsm8k.md)

## Earlier release candidates

RC30 recognizes hash answer headings and abstains when a second declaration follows an answered heading. All 84 labelled completion controls passed. On 33,770 OpenR1 responses it recovered nine decisions and withdrew ten matches, including nine multipart submissions. [Field evaluation, timing and recording](../benchmarks/answer-headings.md)

RC30 was published with four wheels. All ten checks passed on the tagged commit. Anonymous downloads of all four wheels matched their CI digests, and the public Windows wheel reproduced every recorded RC30 verdict on the three shards. [Release and recording](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.30) · [Release CI](https://github.com/hsreika/VeriMath/actions/runs/46893467505)

RC29 adds ordered parallel JSONL grading. On an 11,257-row OpenR1 shard, four workers took 381 ms at the median on Windows, compared with 693 ms for the public RC28 wheel. The same four-worker comparison took 164 vs. 314 ms on Linux x64 and 367 vs. 473 ms on Apple Silicon. All 33,770 verdicts and review reports matched across the three-shard replay on all three systems. [Usage](cli.md#grading-with-multiple-workers) · [Benchmark and recording](../benchmarks/parallel-jsonl.md)

RC28 was published with four wheels. All ten release CI jobs passed on its tagged commit. Anonymous downloads of all four platform wheels matched the CI checksums. A clean install of the published Windows wheel reproduced all 33,770 benchmark verdicts byte for byte and returned the expected TRL rewards on the conflicting-answer regression. [Release files and recording](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.28) · [CI](https://github.com/hsreika/VeriMath/actions/runs/46882049803)

RC28 fixes full-credit rewards for conflicting Markdown and plain answer declarations. On 33,770 original responses it added 130 decisions and withdrew 14 previous matches. [Field results, controls and recording](../benchmarks/markdown-answers.md)

RC27 imports OpenR1 Parquet into completion-mode JSONL. Across two complete shards, it recovered 842 matching and 14 differing choice decisions. The 21,302 rows with unchanged grading mode retained their original verdicts. A third, held-out shard added 390 decisions and withdrew one previous match on a question with two A–D lists. [Usage](openr1.md) · [Evaluation, timing and recording](../benchmarks/openr1-import.md)

RC26 can collect review reasons while grading a dataset. On the 2,048-row OpenR1 replay it grouped all 18 differences and 1,127 ungraded answers. Inspecting the first example in each of the 29 groups reproduced the reported diagnostic. [Evaluation, reproduction and recording](../benchmarks/batch-review.md)

RC25 grades ordered ratios and equivalent fractions for two-part answers. On 55 questions selected by their keys, 41 submissions had independently readable numeric answers. Three differed in order from the key. [Field results and recording](../benchmarks/ratios.md)

RC24 adds a tested path for embedding the library from Cargo. The native example prepares a key, grades an extracted completion, and prints ordered batch decisions. Each supported CI architecture builds and runs it from the packaged crate. [Rust guide](rust.md) · [Clean build benchmark](../benchmarks/README.md#embedding-the-rust-library)

RC23 accepts literal coefficients on the question’s declared variable. All 30 field decisions agreed with independent coefficient comparison. One of the two natural differences identified a wrong dataset key. [Cases, timings and recording](../benchmarks/literal-coefficients.md)

The README now identifies which capabilities ship in the public wheel and gives an isolated one-command CLI trial. On Windows, the median first verdict with an empty uv cache was 1.55 s, and the repeat took 0.51 s. [Method, measurements and recording](../benchmarks/README.md#one-command-cli-trial)

The veRL 0.9.1 reward example runs with the public RC14 wheel. It checks terminal token scores and diagnostics through the configured CPU reward manager. [Setup](verl.md) · [OpenR1 results](../benchmarks/verl-rewards.md)

RC22 CI produces Linux wheels for x86-64 and ARM64 with a glibc 2.17 minimum. The native runners installed each wheel offline on CPython 3.10 through 3.15 and checked all 92 labelled corpus rows on every interpreter. [Measured installation times and recording](../benchmarks/README.md#offline-installation-on-linux)

RC22 grades percentages and ratios using the scale from each question. It decided 24 of 25 reviewed answers and rejected 48 of 50 constructed scale errors. The remaining responses stayed ungraded. Both default CLIs gave byte-identical output on 3,048 earlier rows, and the updated native target completed 50,000 AddressSanitizer fuzz inputs. [Reproduction, timings and recording](../benchmarks/percentages.md)

RC21 adds an optional Inspect AI scorer for saved evaluation logs. Both VeriMath and Inspect math agreed with 24 reviewed OpenR1 integer pairs. Their median rescoring times were 97.08 ms and 285.00 ms on Windows x64. [Results and recording](../benchmarks/inspect-saved-eval.md)

RC20 accepts explicit absolute-error rubrics for π and radical expressions. All five eligible rounded-key examples on two OpenR1 shards and 192 boundary controls agreed with independent Arb arithmetic. [Benchmark and recording](../benchmarks/certified-tolerance.md)

RC19 grades exact constants involving π. The reviewed OpenR1 sample gained three matches. A 2,048-response replay retained all 910 prior decisions and added ten. One mathematically correct geometry answer rounded to its decimal key and received an exact mismatch. [Evaluation and recording](../benchmarks/pi-constants.md)

The source distribution includes the editable quick start. CI installs the archive in a fresh environment and compares the notebook's displayed examples with their executed output. The public RC14 CLI reached a first verdict in 14.43 s median across three fresh Windows environments. [Reproduction and recording](../benchmarks/README.md#time-to-first-verdict)

RC18 can explain a solution-set difference with an exact rational assignment. On 102 original OpenR1 responses and 102 controls it gave independently confirmed points on all 104 mismatches. [Field measurements and recording](../benchmarks/membership-witness.md) · [User guide](python.md#finding-a-counterexample)

RC17 reads per-question grading settings in a TRL rollout. On 169 model responses the callback matched the JSONL CLI on all 133 matches, two differences and 34 abstentions. One CPU optimizer step used both duration and choice questions, checked six advantages and updated the weights. [Evaluation, timings and recording](../benchmarks/mixed-rewards.md)

RC16 grades physical quantities with an explicit question-level unit. It accepted 27 of 28 original submissions, accepted 27 of 28 equivalent conversions, and rejected 54 of 56 wrong scales or dimensions. One final-box layout accounted for all four abstentions. The earlier default and absolute-error workloads produced byte-identical CLI output on 3,048 rows. The new policy passed 50,000 AddressSanitizer fuzz inputs and a CPU GRPO step that changed model weights. [Field evaluation and recording](../benchmarks/units.md) · [Python examples](python.md#grading-physical-quantities)

RC15 adds an opt-in absolute tolerance for rational numerical answers. On 500 distinct OpenR1 questions, all 495 decisions agreed with an independent rational calculation under both exact and fixed-tolerance grading. Six selected natural key disagreements have independent recalculations. In a CPU GRPO optimizer step, an accepted approximation, outside value and unsupported answer received advantages of +0.5, −0.5 and 0, and the model weights changed. AddressSanitizer exercised 50,000 inputs with seed 109. [Benchmark and recording](../benchmarks/absolute-tolerance.md) · [User guide](python.md#grading-with-an-absolute-tolerance)

## RC14 release

RC14 packages answer types and adds source diagnostics. Across 2,048 model responses the engine located 1,130 of 1,138 ungraded results. All 910 grading decisions and all 834 prior source locations agreed with RC13. The Windows release build passed 77 Python tests, 60 Python documentation examples, 12 Rust tests and the Rust documentation example. AddressSanitizer completed 50,000 fuzz inputs with seed 103. [Field audit and recording](../benchmarks/diagnostics.md) · [Release files](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.14)

## Earlier versions

RC13 allows the question to declare a tuple, a finite set or an interval. It agreed with the supplied keys on 70 of 76 reviewed model answers and abstained on six. All 2,048 verdicts in the previous default-mode workload were identical to the public RC12 wheel. On Windows, the installed wheel passed 73 Python tests and 55 executable Python API examples. AddressSanitizer completed 50,000 fuzz inputs. Each of the three new types also passed a one-step CPU GRPO run that checked the optimizer updated weights and that match, mismatch and ungraded answers received advantages of +0.5, −0.5 and 0. [Type-specific evaluation, limitations and recording](../benchmarks/answer-types.md)

RC12 adds final-line grading and corrects full credit for a rejected boxed answer in RC10. Flexible extraction retained all 909 RC11 decisions across two OpenR1 samples and graded one more declared answer. On Windows, 69 Python tests, 12 Rust tests and 44 executable documentation examples passed. AddressSanitizer fuzzing completed 50,000 inputs with seed 83. A one-step CPU GRPO run gave the declared match, declared mismatch and unmarked rejection advantages of +0.5, −0.5 and 0 respectively and changed model weights. The public wheels also include the RC11 arithmetic below. [Release downloads](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.12) · [Extraction measurements](../benchmarks/extraction.md)

RC11 added exact square-root constants. On two OpenR1 samples totalling 2,048 rows, it decided 74 more answers than RC10. An independent symbolic oracle confirmed each new decision. [Field controls, timing comparisons and recording](../benchmarks/radicals.md)

RC10 adds streaming JSON Lines grading. The standalone CLI, installed Python command and Python grading loop agreed on all 1,024 model answers after correcting the handling of a bad reference paired with an oversized candidate. [Throughput measurements and reproduction](../benchmarks/jsonl.md) · [Dataset quick start](cli.md) · [Release downloads](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.10)

RC9 added single-choice grading with caller-supplied labels. It made 1,939 decisions on 3,176 eligible model answers and agreed with the independent terminal-label reading on every decision. The mixed-math sample rose from 21 to 24 decisions when the caller selected choice grading from the question. [Results, abstentions and reproduction](../benchmarks/choices.md)

RC8 added explicit variable selection for polynomials, predicates and interval membership. The two-shard evaluation records 102 decisions and 102 one-point controls. [Field measurements](../benchmarks/named-variables.md) · [RC7 recording](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.7/verimath-rc7-verification.mp4)

RC7 compares explicit interval unions with affine real solution sets. The field evaluation records 49 decisions on 52 qualifying OpenR1 pairs and 52 rejected one-point differences. The sole naturally different pair was outside the single-variable grammar. [RC7 evidence and reproduction](../benchmarks/rc7.md)

RC6 ships the TRL reward function inside the wheel, splits full training rollouts within native limits and checks ordered correctness during batch benchmarks. The CPU GRPO smoke passed using the installed callback. [Test evidence, limitations and release benchmarks](../benchmarks/rc6.md)

The RC6 hosted matrix passed all eight jobs. An anonymous install from the release succeeded on Windows, and pip selected each of the three public platform wheels with the recorded CI digest. GitHub private vulnerability reporting is enabled. The four Dependabot entries for the two PyO3 advisories closed as fixed. [Release](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.6) · [CI verification](https://github.com/hsreika/VeriMath/actions/runs/46795144942)

RC5 updates the Python bindings to PyO3 0.29 for two upstream security fixes.

RC4 makes one Python install sufficient for the CLI and the library. The hosted verification workflow installs its wheel, tests both launchers outside the source tree and offers the tested wheel as a downloadable artifact on main.

RC3 corrects a completion-grading false positive found by checking the shipped RC2 wheel. Given a reference of 3, RC2 awarded credit for `2 \times \boxed{3}` while abstaining for the same input using an ASCII asterisk. RC3 abstains for both and grades a standalone `\boxed{2 \times 3}` as 6. The release includes regression checks for all supported arithmetic and comparison spellings and the TRL callback's missing-reward policy.

- Reproduced ordinary mathematical and Windows API discrepancies on the Math-Verify release and main. Defined the fragment and its solution-set semantics before implementing the evaluator.
- Implemented the Rust kernel, CLI, Python bindings, bounded reference reuse, cooperative cancellation and ordered parallel batches. Added inference-free TRL reward callbacks.
- Reviewed domain restrictions, dotted literals, ambiguous braces, excluded endpoints, repeated references, batch admission and Python string lifetimes. RC2 extends the real-domain solver to affine absolute values with exact handling of negative bounds, coincident roots and disconnected sets. The independent oracle expands absolute values into linear branches and checks every boundary and open cell.
- The OpenR1 coverage pass exposed a completion with distinct boxed minimum and maximum values. The final extraction contract abstains on multiple final boxes and recognizes closed leading reasoning blocks. Display fractions and text fractions share the exact fraction implementation.
- Built on Windows with Rust 1.100.1 and CPython 3.12.16. The release wheels have executed on Windows x64, Alpine Linux x86_64 and Debian Linux x86_64. The Rust core and tests also type-checked for Apple Silicon macOS. The CI matrix covers Ubuntu, Windows and macOS. A local macOS runner was unavailable.
- Ran the Windows x64 coverage-guided libFuzzer target with AddressSanitizer for 75,000 inputs on RC2, using seed 43, the accumulated corpus and the new contract fixtures. It completed without a finding. This is a smoke run.
- The Python suite includes 600 generated chain comparisons and 200 positive scaling/reversal checks. The Rust suite verifies a 74-case labelled corpus. Formatting, Clippy and cargo-deny checks run alongside the tests. See the [benchmark report](../benchmarks/README.md) for measurements.
- Booted Alpine 3.24.4 with kernel 6.18.60 in QEMU on Windows. All eight Rust tests passed, including CLI subprocess exit codes and ordered batches. CPython 3.14.10 installed the x86_64 musllinux 1.2 wheel with its package index disabled. All nine Python tests passed there, including the independent affine oracle and differential checks. This run exercises Linux userspace and kernel behavior under CPU emulation.
- Tested the x86_64 manylinux 2.17 wheel under the same emulated Linux kernel with Debian 12.15 userspace, glibc 2.36 and CPython 3.13.18. Pip installed the wheel and its test dependencies offline. All nine Python tests passed. The Debian filesystem came from the official python:3.13-slim-bookworm image, amd64 manifest sha256:1284ed9f6807edb3fb05db99bce501971395b964ea445bc6d19d4eb5712ffeb6. The oldest glibc version exercised was 2.36. [Python official image](https://hub.docker.com/_/python)
- Ran one optimizer step with TRL 1.19.0 on CPU. With an unscaled group baseline the correct, incorrect and ungraded rows received advantages +0.5, −0.5 and 0. The test checks that the model weights changed using three fixed completions. [Trainer smoke](../examples/trl_cpu_smoke.py)
- Reviewed 64 OpenR1 answer pairs sampled across the training split and recorded labels before grading. All 20 decisions agreed with the review. Sixteen further labelled matches fell outside what the verifier could grade on those inputs. The sample contained one labelled mismatch. [Review and method](../benchmarks/README.md)
- Measured native allocations in three scalar workloads. The degree-16 equality used 28 allocations for two fresh parses, 14 for a prepared reference and zero for two prepared operands. [Allocation benchmark](../benches/allocations.rs)

## Prioritized backlog

The v0.2 work starts from the immutable v0.1.1 artifacts. The complete development-partition audit identifies where new mathematical domains and extraction rules would affect grading. The first source change recovers 217 OpenR1 decisions for fractional coefficients before roots. The next scoped study measures exact trigonometric arguments and reuses the existing degree/radian conversion. [Priorities and architecture](../benchmarks/development-gaps.md) · [Independent validation](../benchmarks/radicals.md#fractional-coefficients-on-square-roots)

1. Obtain a second independent review of the natural disagreements in the rational and mixed-math evaluations. Prioritize units, rounded keys and questions where the key denotes a different quantity from the submitted number. [Question-only export and project review](../benchmarks/rational-key-review.md#reproduce-the-audit)
2. Revisit a TeXForm syntax-tree adapter when a specific family of answers needs more than the native grammar can express. [Measured frontend comparison](../benchmarks/sized-parentheses.md)
3. Validate multi-node placement, a distributed rollout server and an accelerator-backed veRL training worker when a training deployment is available. Generated responses have reached veRL’s reward manager, GRPO calculation and optimizer on one GPU. The CPU checks also cover two local reward actors. [Tested configurations](verl.md)

The source repository accepts private vulnerability reports. [Repository](https://github.com/hsreika/VeriMath) · [Security policy](../SECURITY.md)
