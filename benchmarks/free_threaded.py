"""Compare installed VeriMath wheels on matched standard and free-threaded CPython."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
import sysconfig
from time import perf_counter_ns

from gsm8k import FILES
from stream import FILENAME, pairs


def exercise(data, method, version_expected, free_threaded):
    # Check the unmodified interpreter default both before and after extension import.
    assert bool(sysconfig.get_config_var("Py_GIL_DISABLED")) == free_threaded
    assert sys._is_gil_enabled() == (not free_threaded)
    from verimath import Verifier, verify_iter
    assert sys._is_gil_enabled() == (not free_threaded)
    assert version("verimath") == version_expected
    rows = list(pairs(data))
    assert len(rows) == 5276
    grader = Verifier(extraction="gsm8k", workers=4 if method == "native-batch" else 1)
    def scalar(part):
        return [grader.verify(a, b) for a, b in part]

    with ThreadPoolExecutor(4) as pool:
        size = (len(rows) + 3) // 4
        parts = [rows[i:i+size] for i in range(0, len(rows), size)]
        def run():
            if method == "native-batch":
                return list(verify_iter(rows, verifier=grader, batch_size=128))
            if method == "python-threads":
                return [v for part in pool.map(scalar, parts) for v in part]
            return scalar(rows)

        reference = run()
        digest = hashlib.sha256()
        for r in reference:
            fields = r.status, r.message, r.side, r.offset, r.witness
            digest.update(json.dumps(fields, separators=(",", ":")).encode() + b"\n")
        previous = json.loads(Path(__file__).with_name("stream-results.json").read_bytes())
        assert digest.hexdigest() == previous["methods"]["scalar"]["verdict_sha256"]
        status = [v.status for v in reference]
        samples = []
        for _ in range(11):
            start = perf_counter_ns()
            results = run()
            samples.append(perf_counter_ns() - start)
            assert [v.status for v in results] == status
            del results
    return {"median_ms": median(samples)/1e6, "p95_ms": max(samples)/1e6,
            "samples_ns": samples, "verdict_sha256": digest.hexdigest(),
            "python": sys.version, "gil_enabled": sys._is_gil_enabled()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path)
    parser.add_argument("--baseline-python", type=Path, help="RC32 on standard CPython")
    parser.add_argument("--standard-python", type=Path, help="RC33 on standard CPython")
    parser.add_argument("--threaded-python", type=Path, help="RC33 on free-threaded CPython")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--worker", choices=("scalar", "python-threads", "native-batch"), help=argparse.SUPPRESS)
    parser.add_argument("--version", help=argparse.SUPPRESS)
    parser.add_argument("--free-threaded", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        print(json.dumps(exercise(args.data, args.worker, args.version, args.free_threaded)))
        return
    if not all((args.baseline_python, args.standard_python, args.threaded_python, args.output)):
        parser.error("supply all three interpreters and an output path")
    sha = hashlib.sha256(args.data.read_bytes()).hexdigest()
    assert sha == FILES[FILENAME]
    report = {"input_sha256": sha, "platform": platform.platform(), "rows": 5276, "timings": {}}
    python_versions = set()
    for name, exe, release, ft in [
        ("rc32", args.baseline_python, "0.1.0rc32", False),
        ("rc33", args.standard_python, "0.1.0rc33", False),
        ("rc33t", args.threaded_python, "0.1.0rc33", True),
    ]:
        for method in ("scalar", "python-threads", "native-batch"):
            cmd = [exe.resolve(), str(Path(__file__).resolve()), args.data.resolve(), "--worker", method, "--version", release]
            if ft:
                cmd.append("--free-threaded")
            result = json.loads(subprocess.check_output(cmd, text=True, timeout=120))
            python_versions.add(result["python"].split()[0])
            report["timings"][name + "/" + method] = result
            print(f"{name:5} {method:15} {result['median_ms']:7.2f} ms median  {result['p95_ms']:7.2f} ms p95", flush=True)
    assert len(python_versions) == 1, python_versions
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
