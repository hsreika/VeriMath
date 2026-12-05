# Migrate from v0.1.1 to v0.2.0

VeriMath v0.2.0 keeps the canonical package name `verimath` and the three-way result across Python, Rust, JavaScript and the CLI. Existing v0.1.1 installations remain reproducible with their pinned versions. Registry installation commands resolve to the currently published release.

## Before changing rewards

Replay a representative set with both engine versions and the same question metadata. Record full statuses, source diagnostics and source identifiers. Review new matches, new differences and withdrawn decisions separately. Keep review distinct from a mathematical rejection even if the reward policy assigns them the same score. [Comparative replay](../benchmarks/evidence/v0.2.0/README.md)

## Supply the grading contract

Start with the existing default rubric. Declare variables, measurements, matrix or coordinate rubrics only when the original question establishes them. Declaring extra assumptions solely to decide a case changes the grading protocol. [Supported mathematics](mathematics.md) · [Runtime contracts](api.md)

## JavaScript and the browser

New projects install `npm install verimath`. Existing code importing the legacy `verimath-node` name should update its dependency and imports together. Test browser applications with the matching JavaScript glue and WebAssembly binary from one release. The downloadable HTML checker contains its engine and works offline. [JavaScript reference](node.md) · [Browser integration](browser.md)
