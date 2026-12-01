# Contributing

State the mathematical domain of a proposed change and add a case that distinguishes it from a plausible near miss. A grammar extension needs an explicit interpretation for ambiguous inputs and a bound on its work.

Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked`. In an active Python environment install maturin, pytest, hypothesis and sympy. Run `maturin develop --release --locked` followed by `python -m pytest -q tests`. Run `cargo deny check` for changes to dependencies.

For coverage-guided testing install cargo-fuzz and a nightly Rust toolchain. Run `cargo +nightly fuzz run answers -- -max_total_time=60 -max_len=2048`. On Windows the x64 MSVC toolchain, SDK and matching x64 AddressSanitizer runtime must be discoverable in the developer shell. The target exercises completion extraction and exact reflexivity for successful strict parses.

The CI matrix builds and installs wheels before testing them on Windows, Linux and macOS. Benchmark instructions and input provenance are in [benchmarks](benchmarks/README.md).
