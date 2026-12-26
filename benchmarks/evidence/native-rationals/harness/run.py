"""Rebuild both locked Windows revisions and run the exact arithmetic experiments.

The selected output directory must be new. All compilation and instrumentation
happens under it. The optional OpenR1 input is a preselected development cache.
"""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

from replay import DEV, SAMPLE

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
REVISIONS = {
    "old": "e7a51e9607be0359ab321b2b2b778dae32f42ffd",
    "engine": "a1ef8ebe3d012e421c0eaf7e10e6d5ff3266d07c",
}
HASHES = {
    "old": "68852e48588bd6ea7de0ffe9fffb65752d2206b31280c2205ee7887f74b8447b",
    "engine": "7b3c383cef0446910d1e2da0b3ae85f2e8c72e64b5a204202e2267b3117b0b05",
}


def checkout(root, name):
    src = root / ("baseline" if name == "old" else "versions/engine")
    archive = root / f"{name}.zip"
    subprocess.run(
        # The measured Windows trees use CRLF. Keep hashes independent of
        # the user's global Git settings without changing their checkout.
        ["git", "-c", "core.autocrlf=true", "archive", "--format=zip", "-o", archive, REVISIONS[name]],
        check=True,
        cwd=REPO,
    )
    with zipfile.ZipFile(archive) as z:
        z.extractall(src)
    return src


def run(root, *args, output=None):
    cmd = [sys.executable, "-B", *args]
    print("Running", *args, flush=True)
    if output:
        with output.open("xb") as out:
            subprocess.run(cmd, cwd=root, stdout=out, check=True)
    else:
        subprocess.run(cmd, cwd=root, check=True)


def probe(root, src, name, kind, sample):
    run(root, "probe.py", src, name, kind)
    dest = root / "probes" / name / kind
    if kind == "arithmetic":
        for op, checksum in [("add", 12303689), ("sub", 12592634), ("mul", 10546881), ("div", 13987680)]:
            line = subprocess.check_output([dest / "timing.exe", "1", op], text=True)
            assert int(line.split()[-1]) == checksum
        return
    filename = {
        "stress": "results.json",
        "alloc": "counts.csv",
        "transitions": "counts.csv",
        "profile": "data.csv",
    }[kind]
    command = [dest / "timing.exe"]
    if kind != "stress" and sample is not None:
        command.append(sample)
    with (dest / filename).open("xb") as out:
        subprocess.run(command, stdout=out, check=True)
    if kind == "stress":
        result = json.loads((dest / filename).read_bytes())
        assert result["independent_binary_operations"] >= 1_000_000 and result["mismatches"] == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="A new directory, preferably under .tools")
    parser.add_argument("--cache", type=Path, help="Directory of dev9.jsonl and perf9.jsonl only")
    parser.add_argument("--blood", type=Path, help="Directory of the pinned Blood comparison toolchain")
    parser.add_argument("--measure", action="store_true", help="Run the full serial timing schedule")
    opts = parser.parse_args()
    if not __debug__ or os.getenv("PYTHONOPTIMIZE"):
        parser.error("Run with assertions enabled")
    if sys.platform != "win32" or os.cpu_count() < 9:
        parser.error("These timings require Windows and logical processors 2, 4, 6 and 8")
    root = opts.out.resolve()
    if root.is_relative_to(HERE):
        parser.error("Choose a scratch folder outside the tracked harness")
    for key in ("PYTHONPATH", "VM_PRODUCT_ONLY", "VM_LATENCIES", "VM_BLOCK", "CARGO_TARGET_DIR"):
        os.environ.pop(key, None)
    os.environ.update(
        PYO3_PYTHON=sys.executable,
        PYTHONUTF8="1",
        PYTHONDONTWRITEBYTECODE="1",
        CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C link-arg=/Brepro",
        SOURCE_DATE_EPOCH="1797732133",
    )
    sample = None
    if opts.cache:
        cache = opts.cache.resolve()
        for file, digest in (("dev9.jsonl", DEV), ("perf9.jsonl", SAMPLE)):
            with (cache / file).open("rb") as f:
                assert hashlib.file_digest(f, "sha256").hexdigest() == digest, file
        os.environ["VERIMATH_DEV_CACHE"] = str(cache)
        sample = cache / "perf9.jsonl"
    shutil.copytree(HERE, root, ignore=shutil.ignore_patterns("__pycache__", ".ruff_cache"))
    stages = {}
    for name in REVISIONS:
        stages[name] = checkout(root, name)
        run(root, "build.py", stages[name], name)
        info = json.loads((root / "builds" / name / "build.json").read_bytes())
        assert info["source_digest"] == HASHES[name]
    run(
        root,
        "oracle.py",
        "compare",
        "--baseline",
        "builds/old",
        "--candidate",
        "builds/engine",
        "--output",
        "builds/engine/api.json",
    )
    for name, src in stages.items():
        run(root, "syntax.py", name, *(["--sample"] if sample else []))
        if sample:
            run(root, "replay.py", "compare", name)
        probe(root, src, name, "arithmetic", sample)
        if name == "engine":
            probe(root, src, name, "stress", sample)
        probe(root, src, name, "alloc", sample)
        if sample:
            probe(root, src, name, "profile", sample)
            if name == "engine":
                probe(root, src, name, "transitions", sample)
    if opts.blood:
        probe(root, stages["old"], "raw", "arithmetic", sample)
        run(root, "blood.py", opts.blood.resolve())
    if opts.measure:
        command = ["pwsh", "-NoProfile", "-File", root / "measure.ps1", "-Python", sys.executable]
        if not opts.cache:
            command.append("-NoCache")
        if not opts.blood:
            command.append("-NoBlood")
        subprocess.run(command, cwd=root, check=True)
        if opts.cache:
            run(root, "robustness.py", "measurements/final-full")


if __name__ == "__main__":
    main()
