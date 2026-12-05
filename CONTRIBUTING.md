# Contributing

State the mathematical domain of a proposed change and add a case that distinguishes it from a plausible near miss. A grammar extension needs an explicit interpretation for ambiguous inputs and a bound on its work.

## Run the tests from a checkout

For one mathematical change, run the affected Rust test and the corresponding installed-interface tests. Include a match, a near miss and an input that must go to review. Include a boundary case when the rule touches domains or resource limits. For a finite-set change, these commands check membership and the public Python interface with the checkout’s wheel installed.

~~~sh
cargo test --locked -p verimath --test contract finite_set_operations_preserve_members_and_scope
python -m pytest -q tests/test_answer_types.py
~~~

Use the feature’s labelled examples or a small sample of development questions when measuring a change. Pushes to `development/v0.2` run the Rust contract and labelled examples through both CLIs on Linux. At a mathematical milestone, replay the pinned corpus, compare with the previous engine and check the held-out partition. For the full platform checks, select the development branch under **Run workflow** in **verify** and **Node.js**. Pull requests, pushes to other branches and tags also trigger the platform checks. [Development workflow](https://github.com/hsreika/VeriMath/blob/development/v0.2/.github/workflows/development.yml) · [Dataset procedure](benchmarks/stable.md#openr1-all-questions-and-generations)

For a completion extraction edit, run `cargo test --locked -p verimath --test contract prose_operand` and `python -m verimath check-labels examples/boxed-operands.jsonl` using the checkout’s wheel. These cover diagnostic locations and 46 labelled decisions. The optional benchmark checks both wheels on the same 32 development questions. Save the complete replay, independent holdout and cross-platform checks for a milestone or release. [Reproduction commands and known limitation](benchmarks/boxed-operands.md)

For a multivariable polynomial change, the focused local checks are `cargo test --locked -p verimath --test contract multivariate` and `python -m verimath check-labels examples/multivariate.jsonl` with the checkout’s wheel installed. The latter runs 20 examples covering agreement, disagreement and review. A separate five-question development replay exercises full model responses. [Benchmark and reproduction commands](benchmarks/multivariate.md)

Install stable Rust and a native linker. On Windows, use the x64 Visual Studio Build Tools with the C++ workload and Windows SDK. From the repository root, run the following command with uv installed.

~~~sh
uvx --python 3.12 tox
~~~

This creates an isolated Python environment, builds the Rust extension with the checked-in Cargo.lock, and runs the core Python suite. Use the same command after editing Rust. To run a single test file, use `uvx --python 3.12 tox -- tests/test_choices.py`. If tox 4.32 or later in the 4.x series is already installed, `tox` uses its own Python version by default. [Install uv](https://docs.astral.sh/uv/getting-started/installation/) · [Install Rust](https://www.rust-lang.org/tools/install)

The default suite skips the OpenR1 and Inspect AI integration modules. CI exercises those with their dependencies installed. For Rust changes, also run the following checks.

~~~sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
~~~

For a manually managed Python environment with pip 25.1 or later, run `python -m pip install "maturin>=1.15,<2" --group test`, then `maturin develop --release --locked` and `python -m pytest -q tests`. Repeat the maturin command after changing Rust. Run `cargo deny check` for changes to dependencies.

### Timing the edit and test cycle

On a Ryzen 7 7840HS running Windows 11, the first command took 73.52 seconds for 153 passes and two optional module skips. The checkout started without a Python environment or compiled artifacts. Rust 1.100.1, Python 3.12.16, uv 0.13.10 and tox 4.67.19 were available on the host, with package download caches retained.

To reproduce the edit in a disposable checkout, change `different option labels` to `distinct option labels` in both `src/lib.rs` and `tests/test_cli.py` after the first run. Running pytest directly against the old binary failed both CLI checks. Running `uvx --python 3.12 tox -- tests/test_cli.py::test_cli_choice_mode` rebuilt the extension and passed both in 7.91 seconds. Five unchanged runs of that command had a median of 4.23 seconds. [Terminal recording](examples/contributor-tests.cast)

For Python guide edits, use an environment with the wheel installed and run `python -I -X utf8 tests/check_python_guide.py`. Each console example starts with its own variables. Add `--public` to check the examples for the public release. Move a source-build example into the public part of the guide when its feature ships. [Python guide](docs/python.md)

## Additional checks

For coverage-guided testing install cargo-fuzz and a nightly Rust toolchain. Run `cargo +nightly fuzz run answers -- -max_total_time=60 -max_len=2048`. On Windows the x64 MSVC toolchain, SDK and matching x64 AddressSanitizer runtime must be discoverable in the developer shell. The target exercises completion extraction and exact reflexivity for successful strict parses.

The CI matrix builds and installs wheels before testing them on Windows, Linux and macOS. The Linux packaging job installs the source archive, runs its unpacked tests and executes its notebook from an empty directory. Keep the inputs used by those tests in the archive. Store larger recordings at a versioned documentation URL or release asset and check its digest before replacing a local link. [Package contents and reproduction](docs/repository-audit.md) · [Benchmark instructions and provenance](benchmarks/README.md)

To exercise a real TRL trainer, use a separate Python 3.12 environment with the VeriMath wheel installed. From the repository root run the commands below. The smoke uses a local tokenizer, a randomly initialized GPT-2 and TRL's custom rollout hook. It checks the advantages passed to the loss and verifies that the optimizer changed model weights. The tested environment used Windows x64, PyTorch on CPU and a single process.

~~~sh
python -m pip install "trl==1.19.0" "transformers==5.25.0" "torch==2.15.0" "accelerate==1.16.0" "datasets==5.2.0"
python -m examples.trl_cpu_smoke
~~~

With RC9 or later, run `python -m examples.trl_cpu_smoke --choices` in the same environment for a single-choice rollout. The key is `B`. The fixed completions select `B`, select `C`, or give the ambiguous response `B/C`.

Run `python -m examples.trl_cpu_smoke --final-line` to check the declared-answer protocol. The trainer receives a declared match, a declared mismatch and an unmarked rejection. The test checks their respective advantages of +0.5, −0.5 and 0.

In the RC13 source build, run `python -m examples.trl_cpu_smoke --answer-type tuple` to exercise coordinate order in a real training step. The same option accepts `set` and `interval`.

Run `python -m examples.trl_cpu_smoke --mixed` from an RC17 checkout to grade duration and choice questions in the same optimizer step. The dataset provides different rubrics for the two prompts.

## Linux wheels

CI builds the distributable CPython ABI3 wheels on native x86-64 and ARM64 Linux runners. Maturin uses Zig to link against the manylinux2014 baseline. Each wheel goes through the regular host test suite and a second installation on glibc 2.17, inside a digest-pinned PyPA container with networking disabled. GIL-enabled CPython 3.10 through 3.15 independently let pip choose the wheel and then run the CLI quick start and the labelled contract corpus.

On either Linux architecture, reproduce the wheel build with a Rust toolchain and the following commands. The local installation benchmark prints timings and checks the installed wheel's SHA-256.

~~~sh
python -m pip install "maturin>=1.15,<2" ziglang==0.15.2
maturin build -i python --release --locked --zig --target "$(uname -m)-unknown-linux-gnu" --compatibility manylinux2014 --out dist
python benchmarks/first_verdict.py --wheelhouse dist --output first-verdict.json
~~~

Select a 3.14t or 3.15t interpreter with `-i` for a free-threaded wheel. CI installs each wheel on its corresponding interpreter, checks the GIL state around import, and runs the Python tests. Linux also checks the free-threaded import offline in the glibc 2.17 image. [Compatibility and concurrency benchmark](benchmarks/free-threaded.md)

The CI job records individual installation and first-verdict times in its log. The verify workflow contains the runtime image digests and the offline Docker invocation. [Verify workflow](https://github.com/hsreika/VeriMath/blob/main/.github/workflows/ci.yml) · [PyPA manylinux images](https://github.com/pypa/manylinux) · [Maturin distribution guide](https://www.maturin.rs/distribution)
