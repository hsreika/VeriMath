# v0.1.0 release audit

The first stable release is [v0.1.0 on GitHub](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0). Its manifest identifies all tested artifacts and the exact release commit. Clean public installs verified version 0.1.0 from [PyPI](https://pypi.org/project/verimath/0.1.0/), [npm](https://www.npmjs.com/package/verimath/v/0.1.0) and [crates.io](https://crates.io/api/v1/crates/verimath/0.1.0). The PyPI and Cargo packages used GitHub Actions. The npm owner confirmed publication of the matching CI tarball. The public quick starts point to packages people can install today. The playground identifies its published engine version independently of the documentation version. [Public interface contract](api.md) · [Release evidence](../benchmarks/stable.md)

| Area | Evidence and boundaries |
| --- | --- |
| Mathematics | Exact arithmetic and scoped rules, three-way decisions, bounded parsing and normalization. The reviewed fixtures include unsupported comparisons, conflicting final answers and domain restrictions. [Semantics](semantics.md) |
| Python / Rust / CLI | Shared Rust implementation, structured diagnostics, cancellation and limits, prepared references and ordered batches. CLI exit codes distinguish mathematical differences from ungraded input. [Rust](rust.md) · [Python](python.md) · [CLI](cli.md) |
| JavaScript | Canonical npm name, ES modules and CommonJS, strict TypeScript consumer tests, full runtime bundled. Legacy npm versions retain their migration notice. [Node](node.md) |
| Research coverage | All 20 pinned OpenR1 shards, every available generation, abstention counts by reason and a question-separated evaluation partition. Aggregate agreement with upstream labels is reported separately from fixture truth. [Baseline](../benchmarks/stable.md) |
| Competitive claims | Fixed datasets, package versions, source hashes, timing configuration and measured memory. Scope and error counts accompany the comparisons. [Methodology](../benchmarks/README.md) |
| Adoption | Math-Verify migration accepts original text. TRL and veRL have explicit handling for undecided and operational failures. [Compatibility](compat.md) · [veRL](verl.md) · [Integration proposals](adoption.md) |
| Distribution | CI builds Windows, macOS and two Linux architectures, installs ABI-specific Python wheels and runs standalone CLI, Node and browser tests. Publication is a separate manual operation. [Verification workflow](https://github.com/hsreika/VeriMath/actions/workflows/ci.yml) · [JavaScript workflow](https://github.com/hsreika/VeriMath/actions/workflows/node.yml) |

### Historical v0.1.0 release sequence

For v0.2.0, follow the [protected publication procedure](launch-020.md#protected-release-sequence). It covers immutable drafts, registry provenance and the post-publication website PR.

1. Run `python scripts/check_release.py`, Rust formatting, linting and tests, Python tests and documentation checks. Build and install the Python sdist, wheel, Rust crate and npm tarball in clean consumer environments. Smoke-test the cross-platform CI artifacts from the exact proposed commit.
2. Stage a GitHub draft for tag `v0.1.0` from that commit. Include the four CLI archives, twelve wheels, Python source distribution, canonical npm tarball, Rust crate, standalone HTML, browser module and checksums. SHA-256 identifies each delivered artifact. Rebuilding on a different compiler, OS or toolchain can change its bytes.
3. After maintainer approval, dispatch `publish-pypi.yml` on `main` with the full approved SHA and chosen registry. Both test workflows must have succeeded for that SHA. PyPI uses the existing `pypi` trusted publisher. For npm, authorize workflow `publish-pypi.yml` in `hsreika/VeriMath` for the canonical package, environment `npm`. A local owner-authenticated npm publication of the same tested tarball is also possible. crates.io uses the repository's scoped `CARGO_REGISTRY_TOKEN` in environment `crates-io`. Grant permission to publish new versions of the existing `verimath` crate.
4. Verify the public package bytes and clean installs, then publish the prepared GitHub release. Submit changes to the install examples and `website/published.json` through a pull request using the verified stable releases and SHA-256 values. Check the live playground and a search result again.

To reproduce staging, supply the two successful push-run IDs and the full commit SHA to `python scripts/stage_release.py --version 0.1.0 --sha COMMIT --verify-run VERIFY_ID --node-run NODE_ID --out release-assets`. Use a new destination directory and a GitHub token with read access to workflow artifacts in `GH_TOKEN`. The script checks each artifact against GitHub's size and digest, saves machine-readable provenance and writes `SHA256SUMS.txt`.

### Residual limitations

On Windows x64, two packaging passes from a clean checkout at commit `e1eff69` with the same toolchain and source timestamp produced byte-identical Python wheels, source distributions, Rust crates and npm tarballs. The two passes reused compiled outputs and wrote separate archives. This checks repeatability of packaging on that host. The hosted builds test the other supported operating systems and architectures.

Coverage depends on the question and its rubric. Unseen paraphrases can overlap across evaluation partitions, and a normalized prompt split cannot establish independent mathematical truth. Automatic reward pipelines need explicit operational-failure policies. A second independent human review of natural disagreements and a multi-node, accelerator-backed veRL deployment are still open research tasks. [Current backlog](state.md#prioritized-backlog)

## v0.1.1 maintenance release

[v0.1.1 and its artifact checksums](https://github.com/hsreika/VeriMath/releases/tag/v0.1.1) identify the tested maintenance commit. The `release/0.1.x` branch carries the terminal-box extraction correction. Reproduce it with the [boxed-factor controls](../benchmarks/extraction.md#when-a-box-marks-only-one-factor). Metric-speed support belongs to the development branch. The public package and playground version is listed on the [installation page](install.md).

Stage maintenance artifacts with `--branch release/0.1.x` and the two successful push runs for the same full SHA. After approval, dispatch the registry workflow from that maintenance branch at its reviewed head. The workflow checks the version family, exact commit and both CI runs before any registry upload.

For v0.1.1, GitHub Actions published the Python and Rust packages. npm required owner confirmation for the staged JavaScript tarball. A clean install from each registry matched the staged checksums. [Registry workflow run](https://github.com/hsreika/VeriMath/actions/runs/47253676965)
