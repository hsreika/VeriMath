# Reproducing the native rational comparison

[Results](README.md) · [Sources](sources.md) · [Machine-readable measurements](results.json) · [Run the harness](harness/run.py)

These experiments use two development commits, both carrying the public version string `0.3.0`. Check the Git IDs and binary digests before comparing them. The export pins Windows line endings with a command-local Git setting so the source hashes are independent of your checkout preferences. Installing the published package will give a different build.

## Build and check

Use an x86-64 Windows development shell with MSVC, the Windows SDK, Git, PowerShell 7, Rust 1.100.1 and CPython 3.12.16. The recorded host has 8 cores and 16 logical processors. The scripts pin serial work to logical processor 4 and allow 2, 4, 6 and 8 for the four-worker batches. Those are host-specific choices. The release build takes six Cargo jobs. Keep unrelated builds and benchmarks idle.

Use a full checkout containing both pinned commits. Run from the repository root. Fetching the locked dependencies once is enough for all the Rust builds. The only Python measurement dependency is psutil. The experimental Rust allocation counter already appears in the project's locked development dependencies.

~~~powershell
python -m venv .tools/research-python
$py = (Resolve-Path .tools/research-python/Scripts/python.exe).Path
& $py -m pip install psutil==7.2.2
cargo fetch --locked
$study = "benchmarks/evidence/native-rationals/harness"
& $py -B "$study/run.py" .tools/exact-trial --measure
~~~

Each invocation requires a **new** output folder. Omit `--measure` for just the builds, arithmetic differential, public API oracle, parser checks and allocation counts. Keep assertions enabled. The driver exports the following two trees into that folder and verifies the contents of `src`, `bindings` and `python/verimath` before accepting a build.

| Build | Pinned commit |
| --- | --- |
| `old` | [e7a51e9607be0359ab321b2b2b778dae32f42ffd](https://github.com/hsreika/VeriMath/commit/e7a51e9607be0359ab321b2b2b778dae32f42ffd) |
| `engine` | [a1ef8ebe3d012e421c0eaf7e10e6d5ff3266d07c](https://github.com/hsreika/VeriMath/commit/a1ef8ebe3d012e421c0eaf7e10e6d5ff3266d07c) |

The primary timing binaries use `cargo build --release --locked --offline -p verimath -p verimath-python -j 6`, `SOURCE_DATE_EPOCH=1797732133` and `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS=-C link-arg=/Brepro`. The wrappers load from the matching archive. The engine does not expose benchmark entry points. [Private probes](harness/probe.py) add a temporary module to separate copies and build a timing binary there. Timing probes, allocation counters and inclusive profile timers run separately. Never use an instrumented binary for the end-to-end timings.

The main integrity checks are in [stress.rs](harness/stress.rs), [oracle.py](harness/oracle.py) and [syntax.py](harness/syntax.py). The checker compares normalized results and flags differences in status, side, offset, message and witness. The Python oracle generates independent expected values for a subset of its cases. Other cases detect behavior changes. A matching baseline is insufficient to establish mathematical correctness on its own.

## Add the development replay

The optional `--cache` argument accepts two existing, prefiltered files only. Those files contain model outputs and must remain private. The driver has no raw-shard download or traversal step. It checks both SHA-256 digests before evaluation. [The recorded cache identities](harness/replay.py) also protect the order of questions and generations. Do not substitute an unfiltered dataset.

~~~powershell
& $py -B "$study/run.py" .tools/exact-development --cache .tools --measure
~~~

The inputs come from `open-r1/OpenR1-Math-220k`, configuration `all`, train revision `e4e141ec9dea9f8326f4d347be56105859b2bd68`. The [source manifest](../../openr1-v010-shards.json) pins the originals. The development export contains the original shard and row coordinates for 217,148 rows, including 3,275 development rows from shard 18. The 182,988 normalized development prompts and their 440,433 generations follow the repository's [development split](../../openr1_compare.py). The held-out partition is outside this procedure.

For an existing development-only export, the following describes the exact serialization used to create the two inputs. `rows` must yield only authorized development rows in ascending original source order. Run this conversion with the [earlier cache producer](https://github.com/hsreika/VeriMath/commit/a69d62d812bb49adea7e23396a200c331a5c2356) installed in its own environment. Its historical output fields exist solely to reproduce the input checksums. Neither build uses these fields to infer an answer or assign a verdict.

~~~python
from hashlib import sha256
import json
from verimath import Verifier
from verimath.openr1 import _choices


def line(row):
    return (json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n").encode()


def export(rows, folder):
    graders = {}
    with (folder / "dev9.jsonl").open("xb") as dev, (folder / "perf9.jsonl").open("xb") as perf:
        last = None
        for i, j, row in rows:
            if i != last:
                graders.clear()
                last = i
            answer, problem = row["answer"], row["problem"]
            kind, generations = row["question_type"], row["generations"]
            c = _choices(problem, answer) if kind == "MCQ" else None
            if c not in graders:
                graders[c] = Verifier(choices=c, completion=True, workers=1)
            history = []
            for g, text in enumerate(generations):
                z = graders[c].verify(answer, text)
                history.append([z.status, z.side, z.offset, z.message, z.witness])
                if sha256(f"{i}/{j}/{g}".encode()).digest()[0] < 16:
                    perf.write(line([c, answer, text, problem, kind, z.status]))
            dev.write(line([i, j, c, answer, problem, kind, generations, history]))
~~~

The replay recomputes each choice alphabet from the question and checks the cached alphabet. The optional value-mapping mode routes only eligible explicit boxed letters. It has its own verifier instances and expected-output digest. For the full replay, the cache selection code and verdict comparison run separately from timing. Both builds must reproduce the same two digests and exhaust the same generation sequence.

## Add the native Blood comparison

The optional `--blood` argument expects a local folder containing the following files. The release and LLVM distributions can be extracted without installing them system-wide. Use the x86-64 MSVC environment for linking.

| Directory | Contents |
| --- | --- |
| `primary.git` | Bare clone of [anomalyco/blood](https://github.com/anomalyco/blood) containing commit `f3fc22cb0beab5bef698feaf274a7d472deb61af` |
| `toolchain` | [Blood v0.0.23 for Windows x86-64](https://github.com/anomalyco/blood/releases/download/v0.0.23/blood-0.0.23-windows-x86_64.zip), SHA-256 `5db3eb5c56217271f373b0000e5e6f8943a2eb22bf043af9d9da8aa95a2869dc` |
| `llvm` | [LLVM 21.1.8 win64](https://github.com/llvm/llvm-project/releases/download/llvmorg-21.1.8/LLVM-21.1.8-win64.exe), SHA-256 `7a5386c26497db1691f320121e5b113364dd0274b98e55f15f4dbc00c0450113` |

Verify the downloaded archives with `Get-FileHash` before extraction. The [builder](harness/blood.py) checks the tool versions and exports the pinned rational package, license and notices into a local workspace. The [timed program](harness/bench.blood) uses the shipped standard library and the upstream rational source. A separate entry point checks all 16,384 canonical output pairs against Python Fraction. No Blood code links into VeriMath.

~~~powershell
& $py -B "$study/run.py" .tools/exact-complete --cache .tools --blood .tools/blood --measure
~~~

## Interpret the output

* `builds` contains compiler metadata, binary digests and validation summaries. The compressed per-generation comparison streams remain local.
* `probes` contains independent Rust counters, profiles and arithmetic stress results. Each allocation count must repeat identically five times after setup.
* `measurements/final-*/summary.json` contains paired summaries. `pairs.jsonl` or `blocks.jsonl` preserves order and measurements. The 1,024-call blocks use original order within each run. Their build order is randomized for every pair. The full replay uses a fresh verifier cache per pass and configuration, preserving it across block boundaries. Each build verifies a separate untimed copy of each block before the timed passes.
* `measurements/final-trace` records the run schedule and Windows processor counters. Keep the CPU load, performance limit and frequency information with the results. Nominal clock readings alone cannot rule out throttling.
* The [replay analysis](harness/replay.py) uses measured verification durations only. Throughput is comparisons divided by the sum of timed calls. File input, routing, setup, warm-up, logging and IPC are excluded. The elapsed active loop is reported separately. The sample warms three whole passes, whereas the full run keeps the current block resident. Absolute rates need a matching protocol.
* Each reported change uses the median of the paired percentage changes. The endpoints are separate medians. They can differ slightly from the ratio implied by those endpoints. The interval is the 2.5th and 97.5th percentiles of 6,000 circular moving-block resamples of paired trials, using block width `round(n ** (1/3))` and seed `20261226`. The [sensitivity analysis](harness/robustness.py) instead aggregates durations over all passes on each contiguous block of prompts. It resamples eight consecutive blocks at a time, with wraparound, and checks each chronological quarter and both execution orders.
* Latencies use sorted index `floor(n × p)`. Workload summaries with fewer than 200 calls per trial suppress percentiles, with p99 at 1,000 and p99.9 at 10,000. The sustained batch analysis pools repeated calls for a separate p99. Throughput counts individual answer pairs while batch latencies describe entire batches. Process CPU time has coarse resolution on Windows. Use long runs for utilization.
* Compilation trials use fresh target directories and warmed dependency and filesystem caches. Repeating the schedule requires several GiB for build products. Do not combine those builds with the timing runs.

Regenerate the figure from the checked-in [results file](results.json) with `& $py -B "$study/chart.py"`. The [renderer](harness/chart.py) uses the standard library and replaces only the adjacent `performance.svg`. It never reads model outputs.

The code here consolidates the original separate drivers and provides a new-output-directory guard. The `independent_rebuild` section of the results identifies the new probe hashes and repeat measurements. The arithmetic and allocation probes are separate programs from the CLI and extension. Build times, working memory and CPU timings are observations. The two development binaries, replay fingerprints and deterministic checks are the controls for a rerun. Runtime numbers depend on machine load, compiler, architecture and inputs. Use a repeat of the baseline against itself to assess local variation before interpreting small differences.
