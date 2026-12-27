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
from time import perf_counter, sleep
from urllib.error import HTTPError
from urllib.parse import unquote, urlsplit
from urllib.request import Request, urlopen


SAMPLE_TAG = "v0.1.0"
SAMPLE_RELEASE = f"https://raw.githubusercontent.com/hsreika/VeriMath/{SAMPLE_TAG}/examples"
SAMPLE_SHA256 = "1da3ab161b05cd5a4ef0068655465cd2f5b685adb1f912b10e0147b8596cdcf7"
VERSION = "0.1.0"
CLI_VERSION = "0.1.0"
PYPI_INDEX = "https://pypi.org/simple"
SAMPLE = "answers.jsonl"


def fetch(url, *, last_attempt=None):
    # Retry transient upstream failures before the timed trials. Never
    # retry or skip a failed digest, schema or installation check.
    for attempt in range(3):
        try:
            target = last_attempt if attempt == 2 and last_attempt is not None else url
            with urlopen(target, timeout=60) as response:
                return response.read()
        except HTTPError as error:
            error.close()
            if error.code not in (500, 502, 503, 504) or attempt == 2:
                raise
            sleep(2 ** attempt)


def public_sample():
    # GitHub's raw host can return 503 for the whole retry window.
    # The final attempt fetches the very same tag through the Contents API.
    alternative = Request(
        f"https://api.github.com/repos/hsreika/VeriMath/contents/examples/{SAMPLE}?ref={SAMPLE_TAG}",
        headers={"Accept": "application/vnd.github.raw+json"},
    )
    data = fetch(f"{SAMPLE_RELEASE}/{SAMPLE}", last_attempt=alternative)
    if hashlib.sha256(data).hexdigest() != SAMPLE_SHA256:
        raise ValueError("public example SHA-256 mismatch")
    return data


def public_wheel_hashes():
    files = json.loads(fetch(f"https://pypi.org/pypi/verimath/{VERSION}/json"))["urls"]
    return {item["filename"]: item["digests"]["sha256"] for item in files
            if item["packagetype"] == "bdist_wheel" and not item["yanked"]}


def run(args, cwd, expected=0, *, env=None):
    start = perf_counter()
    process = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=180)
    if process.returncode != expected:
        raise RuntimeError(process.stderr.decode(errors="replace") or process.stdout.decode(errors="replace"))
    return process, perf_counter() - start


def trial(work, sums, sample, links, version, cases, *, public):
    root = Path(__file__).resolve().parents[1]
    readme = (root / "README.md").read_text(encoding="utf-8")
    tutorial = (root / "docs/first-comparison.md").read_text(encoding="utf-8")
    install, = re.findall(r"^~~~sh\n(python -m pip install [^\n]+)\n~~~$", readme, re.M)
    if public:
        assert shlex.split(install) == ["python", "-m", "pip", "install", "verimath"]
    command, = re.findall(r"^~~~sh\n(python -m verimath [^\n]+)\n~~~$", tutorial, re.M)
    grade = shlex.split(command)
    output_block, = re.findall(r"^~~~json\n(.*?)\n~~~$", tutorial, re.M | re.S)
    expected_output = json.loads(output_block)
    env = work / "env"
    python = env / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    _, create = run([sys.executable, "-I", "-m", "venv", env], work)
    requirements = work / "requirements.txt"
    hashes = [f"--hash=sha256:{digest}" for name, digest in sums.items() if name.endswith(".whl")]
    requirements.write_text(" ".join([f"verimath=={version}", *hashes]) + "\n", encoding="utf-8")
    source_args = ["--index-url", PYPI_INDEX] if public else ["--no-index", "-f", links]
    _, install = run([
        python, "-I", "-m", "pip", "--isolated", "--disable-pip-version-check", "--no-input", "--no-cache-dir",
        "install", *source_args, "--only-binary=:all:", "--report", "install.json",
        "--require-hashes", "-r", requirements,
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
    if public:
        assert urlsplit(info["url"]).hostname == "files.pythonhosted.org"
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
        links = None
        version = VERSION
        sums = public_wheel_hashes()
        sums[SAMPLE] = SAMPLE_SHA256
        sample = public_sample()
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
                      release=None if args.wheelhouse else f"https://pypi.org/project/verimath/{version}/", version=version, libc=platform.libc_ver(),
                      contract_rows=len(cases), sample_sha256=sums[SAMPLE], trials=trials, median_seconds=medians)
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
