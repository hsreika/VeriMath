"""Time the public RC14 quick start in disposable, pip-cache-disabled environments."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from urllib.parse import unquote, urlsplit
from urllib.request import urlopen


RELEASE = "https://github.com/hsreika/VeriMath/releases"
TAG = "v0.1.0-rc.14"
VERSION = "0.1.0rc14"
SAMPLE = "answers.jsonl"


def download(name):
    with urlopen(f"{RELEASE}/download/{TAG}/{name}", timeout=60) as response:
        return response.read()


def run(args, cwd, expected=0):
    start = perf_counter()
    process = subprocess.run(args, cwd=cwd, capture_output=True, timeout=180)
    if process.returncode != expected:
        raise RuntimeError(process.stderr.decode(errors="replace") or process.stdout.decode(errors="replace"))
    return process, perf_counter() - start


def trial(work, sums, sample):
    env = work / "env"
    python = env / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    _, create = run([sys.executable, "-I", "-m", "venv", env], work)
    _, install = run([
        python, "-I", "-m", "pip", "--isolated", "--disable-pip-version-check", "--no-input", "--no-cache-dir",
        "install", "--no-index", "--only-binary=:all:", "--report", "install.json",
        "-f", f"{RELEASE}/expanded_assets/{TAG}", f"verimath=={VERSION}",
    ], work)
    cli = [python, "-I", "-m", "verimath"]
    result, first = run([*cli, "1/2", "0.5"], work)
    assert json.loads(result.stdout)["status"] == "equivalent"
    installed, = json.loads((work / "install.json").read_bytes())["install"]
    assert installed["metadata"]["version"] == VERSION
    info = installed["download_info"]
    wheel = Path(unquote(urlsplit(info["url"]).path)).name
    assert wheel.endswith(".whl") and info["archive_info"]["hashes"]["sha256"] == sums[wheel]

    (work / SAMPLE).write_bytes(sample)
    batch, _ = run([*cli, "batch", "--completion", SAMPLE], work)
    rows = [json.loads(line) for line in batch.stdout.splitlines()]
    assert [(row["id"], row["result"]["status"]) for row in rows] == [
        ("fraction", "equivalent"), ("endpoint", "not_equivalent"),
        ("exam-17", "equivalent"), ("exam-18", "unsupported_expression"),
    ]
    summary = json.loads(batch.stderr)
    assert summary == {"rows": 4, "invalid_records": 0,
                       "statuses": {"equivalent": 2, "not_equivalent": 1, "unsupported_expression": 1}}
    detail, _ = run([*cli, "explain", "--completion", "--line", "4", SAMPLE], work, expected=2)
    assert b'JSONL line 4 (id "exam-18")' in detail.stdout and b"A or C" in detail.stdout
    print(result.stdout.decode().strip(), flush=True)
    print(detail.stdout.decode().strip(), flush=True)
    return dict(wheel=wheel, sha256=sums[wheel], summary=summary, seconds={
        "create_environment": create, "install_wheel": install,
        "first_cli_process": first, "total": create + install + first,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    sums = {name: digest for digest, name in (line.split() for line in download("SHA256SUMS.txt").decode().splitlines())}
    sample = download(SAMPLE)
    assert hashlib.sha256(sample).hexdigest() == sums[SAMPLE]
    trials = []
    for index in range(args.trials):
        print(f"Trial {index + 1}: creating an empty environment and installing verimath=={VERSION}", flush=True)
        with TemporaryDirectory() as directory:
            result = trial(Path(directory), sums, sample)
        trials.append(result)
        print(f"Environment creation through first verdict: {result['seconds']['total']:.3f} s", flush=True)
    medians = {key: median(row["seconds"][key] for row in trials) for key in trials[0]["seconds"]}
    print(f"Median over {len(trials)} trial(s): {medians['total']:.3f} s")
    if args.output:
        report = dict(python=platform.python_version(), system=platform.platform(), machine=platform.machine(),
                      release=TAG, sample_sha256=sums[SAMPLE], trials=trials, median_seconds=medians)
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
