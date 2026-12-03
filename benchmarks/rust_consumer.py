"""Build the Rust quick start from a local .crate and measure clean consumer builds."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import tarfile
import tempfile
import time


def run(args, cwd, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(f"{args} exited {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout.strip()


def dependencies(app, flags):
    output = run(["cargo", "tree", "--locked", "--offline", "-e", "normal,build",
                  "--color", "never", "--prefix", "none", "--format", "{p}", *flags], app)
    packages = {tuple(line.split()[:2]) for line in output.splitlines()}
    return sorted(f"{name} {version}" for name, version in packages
                  if name not in {"verimath-consumer", "verimath"})


def benchmark(archive, trials, work):
    source = (work / archive.stem).resolve()
    file_count = unpacked_bytes = 0
    with tarfile.open(archive) as bundle:
        for member in bundle:
            if member.isdir():
                continue
            target = (work / member.name).resolve()
            if not member.isfile() or source not in target.parents:
                raise ValueError(f"unexpected crate member: {member.name}")
            if target.suffix.lower() in {".mp4", ".gif", ".cast"}:
                raise ValueError(f"documentation media in Rust crate: {member.name}")
            file_count += 1
            unpacked_bytes += member.size
            target.parent.mkdir(parents=True, exist_ok=True)
            with bundle.extractfile(member) as reader, target.open("xb") as writer:
                shutil.copyfileobj(reader, writer)
    archive_bytes = archive.stat().st_size
    print(f"{archive_bytes:,} compressed bytes, {unpacked_bytes:,} bytes in {file_count} files", flush=True)
    guide = (source / "docs/rust.md").read_text(encoding="utf-8")
    example, = re.findall(r"^~~~rust\n(.+?)\n~~~$", guide, re.MULTILINE | re.DOTALL)
    app = work / "consumer"
    (app / "src").mkdir(parents=True)
    (app / "src/main.rs").write_text(example + "\n", encoding="utf-8")
    (app / "Cargo.toml").write_text(f'''[workspace]

[package]
name = "verimath-consumer"
version = "0.0.0"
edition = "2024"

[dependencies]
verimath = {{ path = "../{source.name}", default-features = false }}

[features]
default = ["verimath/default"]
serialize = ["verimath/serde"]
''', encoding="utf-8")
    shutil.copyfile(source / "Cargo.lock", app / "Cargo.lock")
    run(["cargo", "fetch"], app)
    modes = {"default": [], "library": ["--no-default-features"]}
    graphs = {name: dependencies(app, flags) for name, flags in modes.items()}
    graphs["serde"] = dependencies(app, ["--no-default-features", "--features", "serialize"])
    for name, packages in graphs.items():
        names = {entry.split()[0] for entry in packages}
        if ("rayon" not in names or "pyo3" in names or
                ("serde" in names) != (name != "library") or
                ("serde_json" in names) != (name == "default")):
            raise ValueError(f"unexpected dependencies for {name}: {packages}")
    report = {
        "archive": archive.name, "archive_sha256": hashlib.sha256(archive.read_bytes()).hexdigest(),
        "archive_bytes": archive_bytes, "unpacked_bytes": unpacked_bytes, "file_count": file_count,
        "consumer_lock_sha256": hashlib.sha256((app / "Cargo.lock").read_bytes()).hexdigest(),
        "platform": platform.platform(), "machine": platform.machine(), "processor": platform.processor(),
        "rustc": run(["rustc", "-Vv"], app), "cargo": run(["cargo", "-V"], app),
        "external_packages": graphs, "trials": [],
    }
    for index in range(trials):
        order = list(modes) if index % 2 == 0 else list(reversed(modes))
        for name in order:
            target = work / f"target-{index}-{name}"
            env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL="0",
                       RUSTC_WRAPPER="", RUSTC_WORKSPACE_WRAPPER="")
            start = time.perf_counter()
            run(["cargo", "build", "--release", "--offline", "--locked", *modes[name]], app, env)
            seconds = round(time.perf_counter() - start, 3)
            exe = target / "release" / ("verimath-consumer.exe" if os.name == "nt" else "verimath-consumer")
            output = run([str(exe)], app, env)
            tags = [line.split(" ", 1)[0] for line in output.splitlines()]
            if tags != ["[equivalent]", "[not_equivalent]", "[unsupported_expression]"]:
                raise ValueError(f"unexpected guide output: {output}")
            if not report["trials"]:
                print(output, flush=True)
                report["output"] = output.splitlines()
            report["trials"].append({"trial": index + 1, "mode": name, "seconds": seconds,
                                     "executable_bytes": exe.stat().st_size})
            print(f"{name:7}  trial {index + 1}  {seconds:.3f} s  "
                  f"{len(graphs[name])} external packages  {exe.stat().st_size:,} bytes", flush=True)
            shutil.rmtree(target)
    report["median_seconds"] = {
        name: statistics.median(row["seconds"] for row in report["trials"] if row["mode"] == name)
        for name in modes
    }
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--trials", type=int, default=3, help="builds per feature configuration")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    with tempfile.TemporaryDirectory() as tmp:
        result = benchmark(args.archive.resolve(), args.trials, Path(tmp))
    if args.output:
        args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
