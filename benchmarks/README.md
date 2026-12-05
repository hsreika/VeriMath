# VeriMath benchmarks

## Run the benchmark suite

From a checkout, use CPython 3.12 with VeriMath installed. The short run uses the installed wheel, the checkout’s labelled fixtures and Python’s standard-library fraction reader. Its only additional dependency is psutil.

~~~sh
python -m pip install psutil==7.2.2
python benchmarks/run.py --engine verimath --engine fraction --rounds 12 --check-contract --output benchmark.json
~~~

The JSON records the package versions, machine, fixture hashes, cold initialization, median and p95 latency, cached and uncached grading, peak process memory, and batch throughput at one to eight workers. Each contract table gives the expected outcome by row and the observed outcome by column. Read the **different → match** and **ungraded → match** cells to find wrong credit and unexpected credit. The command saves the report and exits with code 1 on a fixture disagreement. Running a public release against a newer checkout can reveal features and fixes added since that release. Timings depend on the machine and have no pass threshold.

| What you want to measure | Workload and instructions |
| --- | --- |
| Check a question-specific grading policy | The suite includes [labelled rubrics](../examples/grading-rubrics.jsonl) covering units, tolerance, answer types and intentional review. The RC58 CLI can also run this file directly. [Review labels on 5,276 real submissions](check-labels.md#when-review-is-the-expected-decision) |
| Compare engines on exact math | Install the [benchmark dependencies](requirements.txt) and omit both `--engine` arguments to run VeriMath, Math-Verify, MathHook, SymPy, Fraction and TeXForm. TeXForm measures parsing only. [Pinned source comparisons and methods](#reproduce) |
| Check wrong credit, coverage and abstentions on real answers | [Labelled GSM8K model responses](gsm8k.md#reproduce) · [Inequality replay and endpoint checks](slanted-relations.md) · [Audit disagreements with dataset keys](rational-key-review.md) |
| Measure throughput, memory and worker scaling | [Native versus Python JSONL batches](parallel-jsonl.md) · [Streaming datasets](stream.md) · [Native allocations](../benches/allocations.rs) |
| Measure installation and browser use | [Time to first verdict](#time-to-first-verdict) · [Browser versus native grading](browser-grading.md) · [Finding a flagged character in the editor](browser-locations.md) |

The full Windows run includes two pinned Math-Verify source checkouts. The two reports use the same labelled fixtures. [RC57 full results](rc57-suite.json) · [RC54 public wheel](rc54-suite.json)

## Measured changes

The v0.2 functions milestone decided 224,280 of 456,559 OpenR1 responses. The changed-verdict audit checks both the comparisons against stored keys and the source questions behind new rejections. [Results, limitations and reproduction](functions-milestone.md)

RC58 matched 12 original submissions with cubic units against independently calculated volumes and rejected each comparison when the reference changed by one litre or millilitre. [Calculations, timing and recording](metric-volume.md)

RC57 correctly graded 28 additional original inequality responses and sent a boxed operand in a slanted comparison to review. [Endpoint calculations, full replay and recording](slanted-relations.md)

RC56 recovered four exact comparisons on original OpenR1 responses written with negative exponents. On 25 numerical AQuA options, a specialized Python fraction reader was faster. [Calculations, timings and recording](signed-powers.md)

RC55 reduced median grading time for a degree-32 difference of squares from 225.25 to 18.28 µs. The 144-pair Khan Academy comparison suite went from 500 to 420 µs per sweep. [Workloads, limits and recording](literal-coefficients.md#cost-of-sparse-polynomial-products)

The public RC51 wheel graded a 128-pair scalar batch in 0.336 ms through a Python loop and agreed with all 5,261 GSM8K labels it decided. RC52 corrects a separate full-credit error for conflicting declarations. [Competitor timings, correctness and recordings](rc51-comparison.md)

The standalone Windows CLI took 5.86 ms from process launch through one verdict, compared with 65.50 ms through the installed Python CLI. Both produced identical output for 33,770 model responses. [Standalone CLI measurements](standalone-cli.md)

Eight OpenR1 responses received exact verdicts under a counting rubric. A review of the original questions also found a matrix equation that uses the same notation for a column vector. [Count grading, timings and recording](binomial-counts.md)

Grading two original OpenR1 solutions with both valid keys took 10.97 µs per response in RC47, down from 16.17 µs in RC46. The benchmark also measures later matches in longer lists and replays DROP and GSM8K. [Installed-wheel comparison](shared-candidate.md)

Two valid box areas received the same positive training advantage under a reviewed two-key rubric. A separate DROP replay checked numerical agreement on 5,573 questions with multiple annotations. [Training and benchmark results](accepted-answers.md)

An area rubric graded 53 of 58 original geometry responses, including 38 with explicit area labels that the default parser left ungraded. One box problem admits two different surface areas under its written equations. [Results, calculations and timing](metric-area.md)

The offline browser checker returned its first verdict in 20–110 ms across three desktop engines. All three matched the native CLI on 5,276 GSM8K responses. [Browser measurements and recording](browser-grading.md)

A question-by-question review found eight correct submissions among 26 numerical disagreements with OpenR1 keys. Three constructed answers received credit for repeating defective keys. [Calculations, benchmark and recording](rational-key-review.md)

The Node.js WebAssembly bundle and native Rust CLI returned identical diagnostics on 5,276 GSM8K submissions. The benchmark measures complete single-worker runs from process startup through the last output row. [Timings and recording](node-gsm8k.md)

The angle review compares three unit conventions on 144 original OpenR1 responses, with 432 exact radian controls. [Degree and radian results](angle-units.md)

Comparing the contents of shuffled options exposed eight wrong AQuA keys in independently resolved rows. Grading three original rationales against the reviewed keys removed their incorrect rewards. [Review workflow and timings](choice-key-review.md)

RC42 recognized 92 additional final choices on net across the 254 AQuA test rationales. The comparison includes a separate validation split, all 97,467 training rationales, nine reviewed label disagreements and three full OpenR1 generation shards. [Choice extraction and timings](choice-records.md)

Mapping a disk-backed Hugging Face Dataset took 62.25 ms for 5,276 GSM8K responses in one-worker batches and 179.81 ms row by row. The same adapter was checked on all 254 annotated AQuA test rationales. [Timings, coverage and cache checks](dataset-map.md)

With per-question rules, the Dataset adapter reproduced the CLI’s full verdicts on 169 reviewed OpenR1 submissions. Reopening those saved grades took 6.42 ms on the measured RC59 build. [Mixed-rule benchmark and recording](dataset-map.md#per-question-rules)

Checking supplied correctness labels found 85 false rewards when a one-unit tolerance was applied across the archived GSM8K responses. The same command located two incorrect penalties under previously reviewed OpenR1 keys. [Comparison and recording](check-labels.md)

The TeX-sized parentheses replay checks nine newly graded submissions across 33,770 original responses. It compares the native parser with two TeXForm normalization paths and traces both exact mismatches back to the questions. [Field results and timings](sized-parentheses.md)

The factored-polynomial evaluation compares VeriMath with Khan Academy’s KAS on 144 independently labelled algebra pairs and checks every newly graded answer on three OpenR1 shards. [Coverage and timings](literal-coefficients.md#factored-polynomials)

The μ-MATH evaluation checks full model responses against the accuracy requested in each question. It measures incorrect credit, incorrect penalties and abstentions using independently bounded mathematical answers. [Results and recording](mu-math.md)

The mixed-number quantity benchmark compares grading original submissions with rewriting reference keys into improper fractions. [Field review and timings](mixed-quantities.md)

The mixed-number benchmark grades 118 original submissions and 106 exact-arithmetic controls. It reports warm timings for the full field sample and the subset with independently readable numeric answers. [Results and recording](mixed-numbers.md)

The veRL CPU benchmarks measure reward grading, token decoding and tensor assembly. The mixed rollout uses 169 reviewed answers with 13 rubrics. The worker comparison uses 24 reviewed integer submissions. [Mixed-rubric timings and policy update](verl-rewards.md#mixed-rubrics) · [One and two Ray workers](verl-workers.md)

The OpenR1 importer evaluation compares every verdict on two complete Parquet shards and times the path from a local shard to a verdict file. [Field results and recording](openr1-import.md)

The Markdown extraction evaluation measures 33,770 responses and checks a reproduced full-credit error across conflicting declarations. [Field results and recording](markdown-answers.md)

The hash-heading evaluation checks conflicting declarations against the installed RC29 wheel, reviews the decisions that changed on three complete OpenR1 shards and measures the CLI on 3,072 original responses. [Results and recording](answer-headings.md)

The parallel JSONL benchmark compares one to sixteen workers on original model responses, with a separate four-row startup comparison and sampled resident memory. [Batch scaling results](parallel-jsonl.md)

## Time to first verdict

With uv and CPython 3.12.16 already installed on Windows 11 x64, RC59's PyPI quick start took **3.53 s median with a fresh uv cache** and **0.32 s on repeat**. The three fresh runs ranged from 2.29 to 10.40 s and include the network download. Each cached environment also graded a mismatch and an unsupported answer offline. Reproduce with `python benchmarks/uvx_first_verdict.py --trials 3`. [Raw timings](rc59-pypi-uvx.json) · [Recording of PyPI, npm and Cargo installs](https://github.com/hsreika/VeriMath/releases/download/v0.1.0/registry-install.mp4) · [Terminal transcript](../examples/registry-install.cast)

In one Windows 11 x64 release check with CPython 3.12.16, creating an environment, installing RC57 with pip and grading the first fraction took 12.58 s. With uv already installed, the one-command trial took 1.80 s with an empty cache and 0.45 s on repeat. All 187 prompts in the Python guide passed with the public wheel. These times include the local machine and network costs. [Public install measurements](rc57-public-install.json)

On Windows 11 x64 with CPython 3.12.16 and a Ryzen 7 7840HS, three fresh environments ran the public RC33 quick start in 7.52, 6.64 and 6.61 seconds (median 6.64 s). That includes creating the environment, downloading and installing the wheel with pip's cache disabled, and starting the CLI to grade the first fraction. Afterward, each installation reproduced all 134 prompts in the 23 public Python console examples. Those guide checks took another 0.214 s at the median. [Raw timings and wheel digest](python-guide-first-verdict.json) · [Choose a grading rule](../docs/python.md#choose-a-grading-rule) · [Notebook recording](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.51/percentage-rubric.gif)

In the original Windows 11 x64 run with CPython 3.12.16, three fresh environments reached the first correct verdict in **14.43 s median** (13.47–14.90 s). The median environment creation took 10.45 s, the anonymous RC14 wheel installation 2.76 s, and the first Python CLI process 1.14 s. The last measurement includes process startup. These are elapsed times on one machine and network connection. Pip's download cache was disabled. OS and network caches could persist.

Use the RC27 checkout at `382d53a` to repeat the historical RC14 timings. The current scripts install RC59 from PyPI. Run `python benchmarks/first_verdict.py --trials 3 --output first-verdict.json` on a supported wheel platform with Python, venv and bundled pip 22.2+. Each trial checks the wheel digest against the PyPI release metadata, grades the four-row release example, and inspects its ambiguous answer. The total covers environment creation through the first fraction verdict. The dataset checks run afterwards. [Raw times and hashes](first-verdict-windows.json) · [Terminal recording](../examples/first-verdict.cast)

### Installing in a shared project

The public RC33 wheel was installed alongside `packaging==24.2` from PyPI using the commands and configurations in the project guide. Each fresh uv checkout started with only `pyproject.toml` and `uv.lock` and an empty download cache. A third directory regenerated the same lockfile from the project configuration alone. The lock referenced all 12 released wheels. The pip wheel matched the release checksum and the uv installation loaded the same native binary. [Project setup](../docs/install.md) · [Terminal recording](../examples/project-install.cast)

| Starting point | Commands timed | Median time to first verdict |
| --- | --- | ---: |
| Python application with requirements | Create a virtual environment, install with pip, grade a fraction | 7.56 s |
| uv application with the release source configured | Add VeriMath and grade a fraction | 1.04 s |
| Fresh checkout of the locked uv application | Sync the lock and grade a fraction | 0.69 s |

Four trials ran on Windows 11 x64 with CPython 3.12.16 and uv 0.13.10. Pip's cache was disabled and each uv project received a new cache. The interpreter, uv installation, OS caches and network connection were shared. After sync, `uv run --locked python -m verimath` returned its first verdict in 0.27 s median. The console entry point took 3.06 s in separate fresh checkouts with launcher order alternating by trial. Both returned identical JSON. These timings include process startup. [Raw times and digests](project-install-windows.json) · [Benchmark driver](project_install.py)

To measure the same project workflows against PyPI, run `python benchmarks/project_install.py --trials 4 --compare-launchers --output project-install.json` with uv on the path and a supported Python with bundled pip 22.2 or later.

### One-command CLI trial

With uv 0.13.10 and CPython 3.12.16 already installed, the exact README command reached its first fraction verdict in **1.55 s** on Windows 11 x64. Repeating it with the same uv cache took **0.51 s**. Creating a fresh virtual environment, installing the RC14 wheel with pip and invoking its CLI took **11.17 s**. [Raw times](quickstart-commands-windows.json) · [Recorded terminal session](../examples/uvx-first-verdict.cast)

| Path on the same Ryzen 7 7840HS host | Median | Range over three trials |
| --- | ---: | ---: |
| uvx with an empty tool directory and cache | 1.553 s | 1.530–2.687 s |
| Repeat the same uvx command | 0.514 s | 0.511–0.519 s |
| Create a venv, install with pip and run the CLI | 11.175 s | 11.112–11.257 s |
| First CLI process after pip installation | 0.235 s | 0.231–0.235 s |

Each uvx trial starts in a new directory, runs the command twice, then checks the version and both nonzero grading exit codes offline. Python downloads are disabled. The pip trials follow the uvx trials and use fresh environments with the download cache disabled. These timings include process startup and, for an empty environment, a network install. OS and network caches may persist between trials. Installing uv or Python falls outside the timers.

Run `python benchmarks/uvx_first_verdict.py --trials 3 --output uvx.json` and `python benchmarks/first_verdict.py --trials 3 --output pip.json` on a public-wheel platform. The pip runner also executes each Python example from the README against the installed wheel. [uv tool environments](https://docs.astral.sh/uv/guides/tools/)

### Offline installation on Linux

The RC22 CI wheels installed on native x86-64 and ARM64 Linux with glibc 2.17. Each GIL-enabled interpreter from CPython 3.10 through 3.15 selected the wheel for its architecture. Each installation ran the four-row quick start and reproduced all 92 labelled statuses, including the resource-limit case. The previous x86-64 wheel required glibc 2.34, and the earlier build offered no ARM64 Linux wheel. [Build and test jobs](https://github.com/hsreika/VeriMath/actions/runs/46852217101)

| Native Linux runner | CPython | Wheel install | First CLI process | Environment creation through first verdict |
| --- | --- | ---: | ---: | ---: |
| ARM64 | 3.10.22 | 425 ms | 17.5 ms | 3.72 s |
| ARM64 | 3.15.2 | 406 ms | 15.9 ms | 2.52 s |
| x86-64 | 3.10.22 | 418 ms | 17.2 ms | 3.78 s |
| x86-64 | 3.15.2 | 376 ms | 14.9 ms | 2.57 s |

Each table entry is a median of three fresh environments on one GitHub-hosted runner. CPython 3.11 through 3.14 had one trial each. Pip installed a local SHA-256-checked wheel with its cache disabled inside a container with networking disabled. Totals include environment creation, pip installation and the first CLI comparison. The wheel build, container pull and subsequent corpus checks are outside the timed interval. Runner variation and interpreter startup both affect these numbers. The terminal replay uses the original timestamps from the ARM64 job on CPython 3.15.2. [All timings, wheel hashes and runtime images](linux-wheel-install.json) · [Terminal replay](../examples/linux-wheel.cast) · [Reproduction instructions](../CONTRIBUTING.md#linux-wheels)

## Embedding the Rust library

The [Rust quick start](../docs/rust.md) built and ran as an independent Cargo application against the packaged RC24 crate. The same program verified a prepared answer and printed all three expected batch outcomes in every run. [Raw times and dependency lists](rust-consumer-windows.json) · [Recorded terminal session](../examples/rust-consumer.cast)

| Rust dependency features | External build and runtime packages | Median clean release build | Range over three builds | Application executable |
| --- | ---: | ---: | ---: | ---: |
| Default | 23 | 57.109 s | 52.908–57.552 s | 724,480 bytes |
| `default-features = false` | 12 | 27.579 s | 26.715–30.355 s | 719,872 bytes |

Windows 11 x64, Ryzen 7 7840HS, 16 logical processors, Rust 1.100.1 MSVC. The timer surrounds `cargo build --release --locked --offline` with a fresh target directory each time. The two configurations alternate first position. The dependency fetch, program execution and output checks fall outside the timer. Compiler wrappers and incremental builds were disabled. Filesystem caches could persist. The package count includes unique normal and build dependencies and excludes the application and VeriMath. The optional Serde configuration resolved 19 external packages. Only the default and library-only configurations were timed. These measurements describe compiling an application and do not measure grading throughput.

To reproduce, run `cargo package --locked -p verimath` on a clean checkout. Pass its archive to the runner with Python 3.10+ and a Rust toolchain in your path.

~~~sh
python benchmarks/rust_consumer.py target/package/verimath-0.1.0-rc.24.crate --trials 3 --output rust-build.json
~~~

The JSON records the archive measured before adding the report and recording, the consumer lockfile digest, compiler version, per-trial timings and executable sizes.

### Rust package size after v0.1.0

The v0.1.0 crate on crates.io is 4,197,702 bytes. In a before-and-after packaging run on Windows x64 with Cargo 1.100.1, the previous manifest at `87cafe1` produced a 4.17 MB crate with 428 files. The revised manifest produced a 75.5 kB crate with 35 files, a **98.2% reduction in compressed bytes**. These figures measure the library's source archive. Cargo downloads dependencies separately. [Published crate](https://crates.io/api/v1/crates/verimath/0.1.0) · [Recorded measurement and consumer builds](../examples/rust-package-size.cast)

The smaller archive includes the Rust library, CLI, guide, licences, contract fixtures, tests and allocation benchmark. A clean consumer built with the default features and again with `default-features = false`. Both returned a match, a difference and an ungraded result on the guide's three comparisons. The later [package audit](../docs/repository-audit.md) measures the Python source distribution separately.

To measure a checkout, run the commands below. The report records the archive's SHA-256, compressed size, total file bytes and file count.

~~~sh
cargo package --locked -p verimath
python benchmarks/rust_consumer.py target/package/verimath-0.1.0.crate --trials 1 --output rust-build.json
~~~

## Free-threaded CPython

Compare one Python caller, four Python callers and native batches on regular and free-threaded builds of the same CPython version. [Results and reproduction](free-threaded.md)

## Streaming Python datasets

Compare time to first verdict, total elapsed time and traced Python memory across scalar, eager and streaming grading on original model responses. [Full results and reproduction](stream.md)

## GSM8K model solutions

RC31 graded 5,261 of the 5,276 model solutions archived by the GSM8K authors. Every decision agreed with the published label. The report times nine configurations, including the source rule, Python Decimal and Math-Verify, on the same 480 transcripts. [Results, controls and recording](gsm8k.md)

## Grading workloads

The [one-pass review benchmark](batch-review.md) compares gathering reasons during grading with aggregating the saved results in Python. It checks every verdict byte and opens an example from each group.

The [ordered ratio evaluation](ratios.md) compares full model responses and controlled changes on 55 OpenR1 questions using exact rational cross products and Math-Verify.

The [polynomial coefficient evaluation](literal-coefficients.md) checks 30 full model responses containing ordinary coefficient notation such as `2n`. It includes independent checks of both natural disagreements.

The [certified tolerance evaluation](certified-tolerance.md) compares five original exact submissions against rounded keys and tests 192 nearby decisions against Arb.

The [π evaluation](pi-constants.md) checks ten additional exact decisions on two OpenR1 shards and reports the effect of a rounded answer key.

The [membership witness evaluation](membership-witness.md) checks exact counterexamples against independent set membership on 102 original interval answers and 102 endpoint controls.

The [mixed training evaluation](mixed-rewards.md) compares per-question rewards across the Python callback, scalar verifier and dataset CLI on 169 model responses.

The [physical quantities evaluation](units.md) covers 28 original OpenR1 responses, 84 controlled substitutions and a comparison with Pint.

The speed evaluation covers ten original travel answers and checks all 900 ordered pairs of metric speed units against independently calculated scale factors. [Questions, timings and recording](metric-speeds.md)

The [absolute tolerance evaluation](absolute-tolerance.md) checks 500 distinct questions and compares three methods on 256 exact boundary cases.

The [source diagnostics report](diagnostics.md) checks original UTF-8 positions on 2,048 real responses and times a single-row inspection against a short Python script.

The [answer-type report](answer-types.md) compares tuple, set and interval grading on independently reviewed submissions, reassigned model answers and one-change controls.

The [completion extraction report](extraction.md) measures final-answer handling on two OpenR1 shards and on labelled submissions, rejections and conflicting declarations.

The [square-root report](radicals.md) tracks new decisions against an independent SymPy oracle, incorrect submissions and scalar timing controls on RC11.

The [JSON Lines report](jsonl.md) compares whole-file throughput across the native CLI, the wheel CLI and a Python grading loop on 1,024 complete model answers.

The [single-choice report](choices.md) compares VeriMath with Math-Verify's string extractor on two cohorts chosen from the questions and references before inspecting completions.

The [named-variable report](named-variables.md) compares RC8 source builds with RC7 on two interval shards. The [RC7 report](rc7.md) measures interval coverage, endpoint errors and the common scalar batch. The [RC6 report](rc6.md) measures long training rollouts and a balanced OpenR1 integer sample.

## RC2 scalar baseline

On one Windows 11 machine (AMD Ryzen 7 7840HS, 8 cores / 16 logical CPUs), VeriMath processed the 128-pair serial batch in **0.318 ms**. Math-Verify 0.9.0 took **75.595 ms**. Both returned the expected verdict on every distinct scalar pair. The batch consists of eight repetitions of 16 small, manually labelled pairs.

| Python entry point | Fraction median, µs | Polynomial median / p95, µs | Both operands cached, median µs | Serial 128-pair median, ms | Peak working set, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| VeriMath RC2 | 2.10 | 3.80 / 5.40 | 0.40 | 0.318 | 28.24 |
| Math-Verify 0.9.0 | 786.15 | 2,963.50 / 5,488.80 | 20.80 | 75.595 | 71.67 |
| Math-Verify main ba3d3aa | 769.70 | 3,072.70 / 5,903.60 | 21.80 | 76.736 | 71.12 |
| Math-Verify PR #92 eb44afc | 783.95 | 3,021.85 / 5,948.70 | 30.30 | 81.884 | 71.14 |
| MathHook 0.1.4 | 632.65 | 646.60 / 929.80 | 2.80 | 88.158 | 30.88 |
| SymPy 1.14.0 | 175.45 | 196.90 / 241.40 | 2.50 | 24.013 | 61.27 |
| Python Fraction, rational literals only | 1.80 | — | 0.40 | — | 27.03 |

The first two timing columns use a bounded reference cache. The both-cached column uses the common scalar subset for each engine and a cache for both normalized operands. Fraction sees only literal fractions. A dedicated integer check with Python int took 0.20 µs against VeriMath's 1.80 µs.

The first fraction pair after initialization took 44.3 µs in VeriMath and 51.3 ms in Math-Verify. Warm reference preparation on that pair took 1.5 and 59.9 µs respectively. TeXForm 0.12.0 parsed the scalar fixture strings into documents in a median 1.6 µs. That measurement excludes mathematical comparison.

On the same 128-pair workload the four-worker native batch, including conversion of results back to Python booleans, took 0.122 ms. On 1,024-pair batches the 1, 2, 4 and 8 worker configurations produced 0.44, 0.78, 1.37, 1.81 million pairs per second respectively. Those scaling figures include materializing Python result objects.

## Correctness and coverage

Six absolute-value pairs test open and closed intervals, a shifted and scaled argument, a signed right-hand side, disjoint rays and equality of magnitudes. VeriMath returned all six expected verdicts, with a median of **3.05 µs** and p95 of 3.40 µs. Math-Verify 0.9.0 returned four false negatives and two correct verdicts, with a median of **930.95 µs** and p95 of 15,369.30 µs. Its main and PR snapshots produced the same verdicts. Each pair ran 12 times with reference caching for these timings.

The four ordinary relation fixtures distinguish an open endpoint, a reversed chain, a redundant true link and true versus false constant equations. VeriMath decided all four correctly. Math-Verify returned one correct verdict, one false positive, one false negative and one exception. Both engines passed the 16 shared scalar fixtures. The malformed candidate produced an ungraded VeriMath result. Repetitions of a fixture do not constitute independent correctness evidence.

The 74-row [contract corpus](../fixtures/contract.json) contains 34 equivalences, eleven differences, seven inconclusive cases, fourteen unsupported inputs, seven parse failures and one resource limit. Differential tests independently partition affine branches at kinks and intersections using exact rational arithmetic. Positive scaling and reversal provide additional known-equivalent chains.

On 24 consecutive OpenR1 default/train generations, input sizes ranged from 4,058 to 51,263 UTF-8 bytes. VeriMath made **7/24 decisions (29%)**. It returned six equivalent, one different, four inconclusive, twelve unsupported and one parse failure. Nine reference expressions were already outside the grammar. This is a small ordered convenience sample from a dataset filtered using upstream judges. It measures coverage and extraction behavior. It does not estimate model accuracy. The data card gives Apache-2.0 and identifies the generations as DeepSeek-R1 outputs. Only hashes, row identifiers and measurements are stored here. [Dataset card](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k) · [Row-level results](openr1-results.json)

### Stratified OpenR1 review

Replaying the same 64 first generations with the RC14 public wheel and the RC18 CI wheel produced identical verdict statuses on every row. With option labels derived from eligible questions, both agreed with the existing review on 24 matches and one mismatch, abstained on 11 additional labelled matches, and abstained on all 28 unlabelled pairs. A single labelled mismatch gives little information about false acceptance on incorrect answers. Reproduce with `python benchmarks/review_openr1.py --choices` in each wheel environment. The runner checks the identity and digest of every input. [Per-row outcomes](openr1-reviewed-rc14-rc18.json) · [Prior labels and sampling plan](openr1-review.json)

We divided the pinned 93,733-row default training split into 64 contiguous row-index ranges. Python's random number generator with seed 43 chose one row per range. We used generation zero for every row. A single review compared final answers with the supplied references before running VeriMath on this sample. Each label records its basis. The review withheld labels when a reference was incomplete, a response was unfinished, or a comparison needed a question-specific convention such as mapping an option letter to a value. It did not consult the dataset's judge flags or re-solve the original problems. [Review labels and input hashes](openr1-review.json)

The original RC2 run on the same sample produced the following results.

| Review outcome | Equivalent verdict | Different verdict | Abstention or operational outcome |
| --- | ---: | ---: | ---: |
| Matching answers | 19 | 0 | 16 |
| Different answers | 0 | 1 | 0 |
| Label withheld | 0 | 0 | 28 |

Overall coverage was 20/64 (31.25%). Of the other 44 rows, 36 were unsupported, three failed parsing, three exceeded a resource limit and two were inconclusive. The one confirmed mismatch had reference 19 and final answer 27. The sample contains too few mismatches to estimate a population false-positive rate. [Recorded outcomes](openr1-reviewed-results.json)

### Native heap allocations

The following counts cover a single successful scalar call on the calling Rust thread in the Windows x64 release benchmark. Each cell gives allocation count / cumulative bytes / peak simultaneously live bytes within the call. The verifier has its reference cache disabled. Operands in the prepared columns were normalized before measurement. The benchmark checked that eight independent calls in each cell gave identical counts. [Benchmark source](../benches/allocations.rs)

| Pair | Uncached | Prepared reference | Both prepared |
| --- | ---: | ---: | ---: |
| 1/2 and 0.5 | 15 / 547 / 304 | 5 / 209 / 192 | 0 / 0 / 0 |
| (x+1)^16 and (1+x)^16 | 28 / 8,146 / 3,632 | 14 / 4,177 / 2,496 | 0 / 0 / 0 |
| Absolute-value inequality and equivalent interval constraint | 39 / 5,181 / 1,984 | 16 / 2,170 / 1,520 | 0 / 0 / 0 |

## Reproduce

Build the Python binding in release mode and install [the benchmark dependencies](requirements.txt) in the same environment. These commands assume an activated environment with Rust and Git on PATH.

~~~sh
python -m pip install -r benchmarks/requirements.txt
maturin develop --release --locked
git clone https://github.com/huggingface/Math-Verify .tools/math-verify
git -C .tools/math-verify checkout ba3d3aaff23b3f4cac7a14672b4f6e293d97c98b
git -C .tools/math-verify fetch origin pull/92/head
git -C .tools/math-verify worktree add --detach ../math-verify-pr92 eb44afc815f1ed9d10a91836c2246b8c17c3da97
python benchmarks/run.py --rounds 12 --math-verify-src .tools/math-verify --math-verify-src .tools/math-verify-pr92
python benchmarks/openr1.py
python benchmarks/review_openr1.py
cargo bench --locked --bench allocations
~~~

The [raw report](results.json) includes compiler, dependency and OS versions, corpus SHA-256, uncached, reference-cached and both-cached timings, distinct fraction inputs, isolated preparation and comparison, status counts and batch scaling. The driver runs one fresh process per engine, with one initial pair and one full warm-up sweep per mode. Prepared-cache warmup uses the identical pair sequence. Internal upstream caches stay enabled. Math-Verify runs with upstream timeouts disabled because its Windows default failed on ordinary input. VeriMath's native limits remain enabled.

The serial comparison uses one Python loop and the same 32-entry reference LRU for every engine. The native batch uses its own bounded cache. MathHook uses parse, expand, simplify and is_zero. SymPy parses trusted, project-authored fixtures and compares expanded differences. A separate 64-entry cache measures repeated comparisons with both operands parsed. The pure-Python baselines strip the outer math delimiters only where required by their APIs.

Single-call latency uses perf_counter_ns, the sample median and nearest-rank p95 across 12 timed sweeps. Serial batches use nine measurements and native batches use fifteen. Peak working set covers the entire per-engine subprocess including imports. The separate tracemalloc pass covers Python-tracked allocations during one warm sweep and excludes Rust heap allocation counts. Cold measurements exclude interpreter startup. OS scheduling, clock frequency and background activity were uncontrolled. Results are descriptive measurements from one host.

## Release-candidate field results

RC58 passed all 297labelled checks. It accepted 14 of 16 reviewed counting submissions and rejected the two wrong answers. [Benchmark report](rc58-suite.json) · [Independent calculations and recording](factorial-counts.md)

RC57 passed all 274 labelled benchmark cases. On a replay of 68,505 OpenR1 responses, it graded 28 additional inequality answers and preserved every earlier decision from RC56. [Benchmark report](rc57-suite.json) · [Endpoint checks and recording](slanted-relations.md)

The RC51 wheel took 0.336 ms to grade 128 short fraction and polynomial pairs through a Python loop, compared with 69.432 ms for Math-Verify 0.9.0 on the same workload. RC51 can award credit when a nonbreaking space hides a conflicting final answer. RC52 introduced the fix. [Benchmarks, limitations and recordings](rc51-comparison.md)

On AQuA's validation split, the RC42 source build read a final choice in 192 of 254 annotated rationales, up from 107 in RC41. Each of the 192 agreed with an independent reading of the submitted letter. [Coverage, timings and nine training-label disagreements](choice-records.md)

On 33,770 original OpenR1 responses, RC30 recovered nine decisions and withdrew ten matches. Nine withdrawals came from multipart responses where a scalar key covered only part of the submission. A repeated correct answer also went to review. [Field results, controls and timings](answer-headings.md)

On a stratified sample of 64 OpenR1 responses, RC14 decided 25. All 25 agreed with the prior review, including one mismatch. The 39 abstentions included 11 reviewed matches and 28 pairs without a correctness label. The benchmark reports both coverage and agreement. [Field review](README.md#stratified-openr1-review) · [Performance comparisons](README.md)
