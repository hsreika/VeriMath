# Contributing

State the mathematical domain and the claim a new rule can prove. Extend the existing tests with an equivalent answer, a near miss and an input that must go to review. Cover boundaries when a rule affects domains, extraction or resource limits. Update the [mathematics guide](docs/mathematics.md) or [semantic contract](docs/semantics.md) alongside the implementation.

## Work in existing suites and guides

- Extend a topic guide, a labelled JSONL corpus or an existing test module when it already covers the subject. A new tracked file should have a distinct reader, workflow or test responsibility.
- Use a small development sample for exploratory work. Keep dataset revisions, independent expected answers and limits explicit. Reserve the held-out partition for release evaluation after pinning the engine revision. [Benchmark procedures](benchmarks/README.md)
- Write routine results, captures, screenshots and temporary experiments under `.tools/`. CI artifacts and PR attachments are appropriate for validation media. Promote selected raw measurements and reproduction instructions to a versioned evidence directory for a published claim. Historical measurements stay tied to their own source and engine.
- Prefer runnable examples, automated tests and the interactive playground. A feature normally needs correctness tests and a documentation update. A video, GIF, terminal recording or standalone research report is optional. Keep only demonstrations of enduring user workflows. Host promotional videos outside Git and use future release assets for justified version-specific media.
- Check consumers before retiring a file, including Markdown and website links, package include rules, CI, code imports, data readers and tests. Give historical reports and recordings a permanent source reference and preserve previously published documentation downloads. [Research archive](docs/research-history.md)

## Run the tests from a checkout

Install stable Rust and a native linker. Windows builds use x64 Visual Studio Build Tools with the C++ workload and Windows SDK. From the repository root:

~~~sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
uvx --python 3.12 tox
~~~

Tox builds the extension from the checkout and runs the Python tests. Use `uvx --python 3.12 tox -- tests/test_choices.py` for a focused change. Alternatively, install `maturin>=1.17,<2` and the test dependency group into a virtual environment, run `maturin develop --release --locked`, then run pytest. Rebuild after editing Rust. Run `cargo deny check` for dependency changes.

With the checkout wheel installed, run `python benchmarks/suite.py correctness --group structures --rust` for structured answers or omit the group for every labelled corpus. Run `python -I -X utf8 tests/check_python_guide.py` for public Python examples. The optional OpenR1, Datasets, Inspect AI, TRL and veRL integrations have separate environments in CI. [Runnable workflows](examples/README.md)

For coverage-guided testing install cargo-fuzz and a nightly toolchain, then run `cargo +nightly fuzz run answers -- -max_total_time=60 -max_len=2048`. The target exercises extraction and exact reflexivity of accepted strict inputs. Windows also requires the matching x64 AddressSanitizer runtime.

## Packaging and review

CI builds and installs wheels across Linux, macOS and Windows. Linux checks include ARM64, x86-64, the manylinux compatibility baseline and a clean source installation with its tests and notebook. Keep their fixture inputs available in the packages. The Node workflow exercises the installed package, types, browser module, offline checker and documentation.

Build the Python source distribution with `maturin sdist --out dist`. The archive includes the Rust core and Python bindings. Maturin 1.17 or newer trims the workspace lockfile to those members. In a fresh extraction, run `maturin build --release --locked` without regenerating `Cargo.lock`. Keep the full checkout lockfile unchanged.

Open a pull request to protected `main`. Keep it up to date and require both aggregate checks. Publication and a production website promotion follow the [release engineering procedure](docs/maintainers/release-engineering.md). Contributions to the portal follow the [website guide](docs/maintainers/website.md).
