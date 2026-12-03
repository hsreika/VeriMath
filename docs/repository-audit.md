# Repository and package audit after v0.1.0

The audit started at [commit 1d81215](https://github.com/hsreika/VeriMath/tree/1d81215e7c22067fac8bfdd56da586182b9b9a34). The failed macOS Python 3.13 job on the earlier documentation commit stopped during runner setup. Rerunning that job on the original commit passed. [GitHub job, attempt 2](https://github.com/hsreika/VeriMath/actions/runs/47135158791/job/144373165869)

## Tracked files

The starting tree contained 519 files and 6,942,478 bytes of file content. The audit read every committed blob and checked the structured JSON, notebooks, JSON Lines and terminal recordings. Counts below assign each path one primary purpose. The inventory script emits every path with its category, exact byte count and Git blob ID. Run it on either revision to inspect individual decisions. [Inventory script](../scripts/audit_tree.py)

| Primary purpose | Before | After |
| --- | ---: | ---: |
| Production source | 34 | 34 |
| Required build infrastructure, including licences and notices | 24 | 25 |
| Tests and mathematical fixtures | 53 | 53 |
| Documentation, examples and website | 49 | 50 |
| Reproducible research evidence | 245 | 245 |
| Demonstration media | 89 | 75 |
| Historical artifacts | 25 | 25 |
| Unnecessary generated output | 0 | 0 |
| **Total** | **519** | **507** |

Historical results explicitly named for a release candidate remain available alongside the benchmark programs. Two Math-Verify JSON files contain identical bytes but record separate executions against the release and an upstream checkout. Keeping both filenames preserves those observations and their references. [Upstream validation](../research/validation.md)

Fourteen MP4/GIF files accounted for 3,604,516 bytes. Thirteen are individually downloadable from GitHub Releases. Five were already present and eight were added to releases whose tagged source contains the exact recording. The current walkthrough was recorded after v0.1.0; the documentation links to the later commit containing those bytes. Every destination was downloaded and matched by SHA-256. All pre-existing release assets retained their IDs, digests, sizes and modification times. [Current walkthrough](adoption.md) · [v0.1.0 downloads](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0)

At the [audit commit](https://github.com/hsreika/VeriMath/tree/ef7d9c7e201d7a9302d5f5cc36a18d46825832d1), the main tree contained zero MP4s or GIFs and retained all 75 lightweight terminal recordings with their examples. Existing tags retain the original paths. Full clones retain historical blobs. The reduction applies to the source tree and shallow checkouts.

## Distribution contents

These are compressed bytes from local Windows x64 builds with Rust 1.100.1 and Maturin 1.16.0. Both sides used the same engine source and the same source timestamp. File counts include regular archive entries. Cargo embeds version-control metadata, so a later clean commit can differ by a few bytes.

| Distribution | Files before | Files after | Bytes before | Bytes after |
| --- | ---: | ---: | ---: | ---: |
| Python source | 489 | 96 | 4,260,463 | 164,473 |
| Rust crate | 35 | 33 | 75,749 | 73,923 |
| Python wheel, Windows x64 ABI3 | 19 | 19 | 637,391 | 637,391 |
| npm tarball | 8 | 8 | 194,292 | 194,292 |

The **Python source archive is 96.1% smaller**. It includes the editable quick start, Python tests and their inputs, the Rust core, bindings and licences. Two rollout JSON files supply recorded generated answers to a regression test. Other research data and walkthroughs remain accessible through the repository and documentation. The Rust crate includes its contract fixture, tests, allocation benchmark and CLI example. The two extraction fixtures belong to the Python and browser tests. The Windows wheel and npm tarball were byte-identical across this packaging change.

The published v0.1.0 Python source distribution has 479 files and 4,279,974 bytes. Its Rust crate has 423 files and 4,197,702 bytes. The table starts after the earlier Rust packaging improvement. [Published release and checksums](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0) · [Earlier Rust measurement](../benchmarks/README.md#rust-package-size-after-v010)

## Reproduce the checks

~~~sh
python scripts/audit_tree.py 1d81215 --output before.csv
python scripts/audit_tree.py ef7d9c7 --output after.csv
cargo package --list --locked -p verimath
cargo package --locked -p verimath
python benchmarks/rust_consumer.py target/package/verimath-0.1.0.crate --trials 1
maturin sdist --out dist
maturin build --release --locked --out dist
node bindings-node/build.mjs
npm pack ./dist/node --dry-run --json
~~~

The clean Rust consumer built with both feature configurations. A fresh npm project installed the packed tarball offline. The Windows wheel and the source archive installed into separate Python environments. The extracted source suite passed 228 tests on that host, with five optional tests skipped. All seven notebook examples reproduced their displayed outputs. The benchmark rerun matched all 297 labelled contract outcomes. Use the installed wheel with `python benchmarks/run.py --engine verimath --engine fraction --check-contract --output local-benchmark.json` to repeat that comparison. [Benchmark protocol](../benchmarks/README.md) · [Source archive check](../tests/check_sdist.py)
