"""Time the public quick start or test wheels built from this checkout in clean environments."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from urllib.parse import unquote, urlsplit
from urllib.request import urlopen


RELEASE = "https://github.com/hsreika/VeriMath/releases"
TAG = "v0.1.0-rc.57"
VERSION = "0.1.0rc57"
SAMPLE = "answers.jsonl"


def download(name):
    with urlopen(f"{RELEASE}/download/{TAG}/{name}", timeout=60) as response:
        return response.read()


def run(args, cwd, expected=0, *, env=None):
    start = perf_counter()
    process = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=180)
    if process.returncode != expected:
        raise RuntimeError(process.stderr.decode(errors="replace") or process.stdout.decode(errors="replace"))
    return process, perf_counter() - start


def trial(work, sums, sample, links, version, cases, *, public):
    readme = (Path(__file__).resolve().parents[1] / "README.md").read_text(encoding="utf-8")
    install_block, = re.findall(r"^~~~sh\n(python -m pip install [^\n]+\n[^\n]+)\n~~~$", readme, re.M)
    documented_install, grade = map(shlex.split, install_block.splitlines())
    if public:
        assert documented_install == ["python", "-m", "pip", "install", "--no-index", "-f", links, f"verimath=={version}"]
    assert grade[:3] == ["python", "-m", "verimath"]
    expected_output = json.loads(re.search(r"^~~~json\n(.+?)\n~~~$", readme, re.M | re.S)[1])
    env = work / "env"
    python = env / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    _, create = run([sys.executable, "-I", "-m", "venv", env], work)
    requirements = work / "requirements.txt"
    hashes = [f"--hash=sha256:{digest}" for name, digest in sums.items() if name.endswith(".whl")]
    requirements.write_text(" ".join([f"verimath=={version}", *hashes]) + "\n", encoding="utf-8")
    _, install = run([
        python, "-I", "-m", "pip", "--isolated", "--disable-pip-version-check", "--no-input", "--no-cache-dir",
        "install", "--no-index", "--only-binary=:all:", "--report", "install.json",
        "--require-hashes", "-f", links, "-r", requirements,
    ], work)
    cli = [python, "-I", "-m", "verimath"]
    result, first = run([python, "-I", *grade[1:]], work)
    assert json.loads(result.stdout) == expected_output and expected_output["status"] == "equivalent"
    run([python, "-IWerror::RuntimeWarning", "-c",
         "import sysconfig,sys; ft=bool(sysconfig.get_config_var('Py_GIL_DISABLED')); "
         "from verimath import verify; assert getattr(sys, '_is_gil_enabled', lambda: True)() != ft"], work)
    installed, = json.loads((work / "install.json").read_bytes())["install"]
    assert installed["metadata"]["version"] == version
    info = installed["download_info"]
    wheel = Path(unquote(urlsplit(info["url"]).path)).name
    # Older pip reports can omit the digest. Pip has already checked the allowed
    # wheel hashes before installation, including on those interpreter versions.
    assert wheel.endswith(".whl") and wheel in sums
    archive = info["archive_info"]
    if digest := archive.get("hashes", {}).get("sha256"):
        assert digest == sums[wheel]
    elif legacy := archive.get("hash"):
        assert legacy == f"sha256={sums[wheel]}"

    examples = re.findall(r"^~~~python\n(.*?)^~~~$", readme, re.MULTILINE | re.DOTALL)
    assert examples, "Expected a Python quick start in README.md"
    for example in examples:
        run([python, "-I", "-c", example], work)
    print(f"Verified {len(examples)} independent README Python examples", flush=True)
    guide = Path(__file__).resolve().parents[1] / "tests/check_python_guide.py"
    scope = ["--public"] if public else []
    checked, guide_seconds = run([python, "-I", "-X", "utf8", guide, *scope], work)
    guide_result = checked.stdout.decode("utf-8").strip()
    print(guide_result, flush=True)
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
    if cases:
        fixture = work / "contract.jsonl"
        fixture.write_text("\n".join(json.dumps(case) for case in cases), encoding="utf-8")
        # The labelled resource-limit case makes the command exit with status 2.
        contract, _ = run([*cli, "batch", fixture], work, expected=2)
        statuses = [json.loads(line)["result"]["status"] for line in contract.stdout.splitlines()]
        assert statuses == [case["status"] for case in cases]
        print(f"{len(cases)} ordered contract verdicts verified", flush=True)
    return dict(wheel=wheel, sha256=sums[wheel], summary=summary, guide=guide_result, seconds={
        "create_environment": create, "install_wheel": install,
        "first_cli_process": first, "total": create + install + first,
        "python_guide_after_first_verdict": guide_seconds,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--wheelhouse", type=Path, help="test local wheels from this checkout with no index")
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    cases = []
    if args.wheelhouse:
        links = args.wheelhouse.resolve()
        wheels = sorted(links.glob("verimath-*.whl"))
        versions = {wheel.name.split("-")[1] for wheel in wheels}
        if len(versions) != 1:
            parser.error("--wheelhouse must contain VeriMath wheels of exactly one version")
        version, = versions
        sums = {wheel.name: hashlib.sha256(wheel.read_bytes()).hexdigest() for wheel in wheels}
        root = Path(__file__).resolve().parents[1]
        sample = (root / "examples" / SAMPLE).read_bytes()
        sums[SAMPLE] = hashlib.sha256(sample).hexdigest()
        cases = json.loads((root / "fixtures/contract.json").read_text(encoding="utf-8"))
    else:
        links = f"{RELEASE}/expanded_assets/{TAG}"
        version = VERSION
        sums = {name: digest for digest, name in (line.split() for line in download("SHA256SUMS.txt").decode().splitlines())}
        sample = download(SAMPLE)
        assert hashlib.sha256(sample).hexdigest() == sums[SAMPLE]
    trials = []
    for index in range(args.trials):
        print(f"Trial {index + 1}: creating an empty environment and installing verimath=={version}", flush=True)
        with TemporaryDirectory() as directory:
            result = trial(Path(directory), sums, sample, links, version, cases, public=args.wheelhouse is None)
        trials.append(result)
        print(f"Environment creation through first verdict: {result['seconds']['total']:.3f} s", flush=True)
    medians = {key: median(row["seconds"][key] for row in trials) for key in trials[0]["seconds"]}
    print(f"Median over {len(trials)} trial(s): {medians['total']:.3f} s")
    if args.output:
        report = dict(python=platform.python_version(), system=platform.platform(), machine=platform.machine(),
                      release=None if args.wheelhouse else TAG, version=version, libc=platform.libc_ver(),
                      contract_rows=len(cases), sample_sha256=sums[SAMPLE], trials=trials, median_seconds=medians)
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
