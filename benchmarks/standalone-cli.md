# Standalone CLI download

The RC51 Windows x64 archive contains a 1,211,904-byte executable, the example dataset and license notices in a 558,364-byte ZIP. After extraction, a fresh CLI process graded `1/2` against `.5` in a median of **5.86 ms**. The same command through an installed RC51 Python wheel took **65.50 ms**. [Get the CLI](../docs/rust.md#run-the-standalone-cli) · [Terminal recording](../examples/standalone-cli.cast)

| Windows 11, Ryzen 7 7840HS | Standalone median | Standalone p95 | Python CLI median | Python CLI p95 |
| --- | ---: | ---: | ---: | ---: |
| Process startup through one verdict | 5.86 ms | 7.77 ms | 65.50 ms | 71.74 ms |
| Process startup through 11,257 OpenR1 responses, four workers | 227.33 ms | 234.79 ms | 275.61 ms | 292.37 ms |

On three pinned first-generation exports from OpenR1-Math-220k, both executables reproduced the recorded output hashes for all **33,770 responses**, including IDs, status, source offsets and witnesses. The paths use the same Rust grading engine. Their difference on a short-lived command includes Python interpreter and extension startup. [Corpus and input hashes](binomial-counts-results.json) · [Raw trial times](standalone-cli-windows.json)

The standalone executable was built with rustc 1.100.1 in release mode with the static MSVC runtime. The comparison used the Windows RC51 wheel and CPython 3.12.16. Each trial launched a new process with an empty `PATH`, collected its output and waited for exit. One paired warm-up preceded eleven trials for the single verdict and seven for the full shard. Method order alternated. The table gives medians and nearest-rank p95 values with warm filesystem caches. Download, archive extraction and hash checks were outside the timed runs. [Benchmark driver](standalone_cli.py)

The tagged builds measured median time from process start to one verdict on all four hosted machines. Each pair below used the standalone CLI and the matching Python 3.10 wheel on the same runner.

| Hosted machine | Standalone | Python CLI |
| --- | ---: | ---: |
| Windows x64 | 6.23 ms | 32.58 ms |
| Apple Silicon macOS | 6.50 ms | 40.49 ms |
| Linux x86-64 | 1.48 ms | 22.03 ms |
| Linux ARM64 | 1.32 ms | 19.76 ms |

Independent downloads of the four release archives matched the checksums from those jobs. The released Windows ZIP is 558,410 bytes. Its executable and the downloaded wheel reproduced all 33,770 recorded verdicts on the Windows machine above. [Tagged platform checks](https://github.com/hsreika/VeriMath/actions/runs/47006095723) · [Release downloads and recording](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.51)

## Check a download

Run the following in a checkout with a packaged archive for the local machine. The driver extracts to a fresh temporary directory, runs three single-pair commands with their expected exit codes, grades the included dataset and checks 92 contract examples through the batch interface.

~~~sh
python benchmarks/standalone_cli.py PATH_TO_ARCHIVE
~~~

Add `--python PATH_TO_WHEEL_PYTHON` to compare process latency with an installed wheel of the same version. To repeat the field measurement, supply the three input files in shard order.

~~~sh
python benchmarks/standalone_cli.py PATH_TO_ARCHIVE --python PATH_TO_WHEEL_PYTHON --shards shard0.jsonl shard1.jsonl shard19.jsonl --output standalone-results.json
~~~

The Linux builds target glibc 2.17 using cargo-zigbuild. The workflow runs the extracted files again inside the existing glibc 2.17 test images with networking disabled. The macOS build targets Apple Silicon with a deployment target of 11.0. CI exercises the archive on its hosted macOS version. Desktop checks cover command-line execution. The builds use no developer signing credentials. [Build workflow](https://github.com/hsreika/VeriMath/blob/main/.github/workflows/ci.yml) · [cargo-zigbuild targets](https://github.com/rust-cross/cargo-zigbuild#specify-glibc-version) · [Rust macOS support](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html)
