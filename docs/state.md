# Development state · 2 December 2026

## Local release candidate

- Reproduced ordinary mathematical and Windows API discrepancies on the Math-Verify release and main. Defined the fragment and its solution-set semantics before implementing the evaluator.
- Implemented the Rust kernel, CLI, Python bindings, bounded reference reuse, cooperative cancellation and ordered parallel batches. Added inference-free TRL reward callbacks.
- Reviewed domain restrictions, dotted literals, ambiguous braces, excluded endpoints, repeated references, batch admission and Python string lifetimes. Tested the relation normal form against an independent exact partition of the real line.
- The OpenR1 coverage pass exposed a completion with distinct boxed minimum and maximum values. The final extraction contract abstains on multiple final boxes and recognizes closed leading reasoning blocks. Display fractions and text fractions share the exact fraction implementation.
- Built on Windows with Rust 1.100.1 and CPython 3.12.16. The Rust core and tests also type-checked for x86_64 Linux and Apple Silicon macOS. CI is configured for native execution on all three systems.
- Ran the Windows x64 coverage-guided libFuzzer target with AddressSanitizer. The final 75,000-run pass used seed 42 and the accumulated corpus from the initial pass. It completed without a finding. This is a smoke run.
- All eight Python test functions, the Rust integration/unit suite, formatting, Clippy and the cargo-deny advisory, license, source and dependency checks are release checks. See the [benchmark report](../benchmarks/README.md) for measurements and corpus counts.

## Prioritized backlog

1. Run the configured CI matrix on native Linux and macOS runners before a public release. Select the public project identity and a private security contact.
2. Evaluate extraction and abstention on a larger stratified sample with independently adjudicated answers. The 24-row field sample highlights multi-part responses, multiple-choice answers, radicands and units.
3. Consider absolute-value affine inequalities only after specifying the real-domain semantics and supplying an independent interval oracle. Evaluate a TeXForm frontend if wider TeX coverage justifies a second grammar layer.
4. Profile native allocations on longer polynomial workloads before changing coefficient storage. Investigate a separate free-threaded Python build if downstream users need it.
5. Validate reward masking in a full trainer and deployment-specific veRL reward manager. The CPU smoke tests cover the callback interface and its policy hooks.

The release candidate uses the provisional local identity. No remote repository, package or release was created.
