"""Measure installed Python graders while reading the original GSM8K model archive."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from time import perf_counter_ns
import tracemalloc

from gsm8k import FILES, MODELS, REV

FILENAME = "example_model_solutions.jsonl"
METHODS = ("scalar", "eager", "manual", "stream")


def pairs(path, *, copies=1):
    for _ in range(copies):
        with path.open("rb") as source:
            for line in source:
                row = json.loads(line)
                for model in MODELS:
                    yield row["ground_truth"], row[model]["solution"]


def grade_method(name):
    from verimath import Verifier
    grader = Verifier(extraction="gsm8k", workers=4)
    if name == "stream":
        from verimath import verify_iter
        return lambda rows: verify_iter(rows, verifier=grader)
    if name == "scalar":
        return lambda rows: (grader.verify(a, b) for a, b in rows)

    def manual(rows):
        if name == "eager":
            rows = iter(list(rows))
        while batch := list(islice(rows, 128)):
            yield from grader.verify_batch(batch)
    return manual


def sweep(grade, path):
    start = perf_counter_ns()
    results = iter(grade(pairs(path)))
    first = next(results)
    first_ns = perf_counter_ns() - start
    counts = Counter([first.status])
    counts.update(r.status for r in results)
    return first_ns, perf_counter_ns() - start, counts


def worker(method, path, measure):
    installed = version("verimath")
    assert installed == ("0.1.0rc32" if method == "stream" else "0.1.0rc31"), installed
    grade = grade_method(method)
    if measure == "memory":
        tracemalloc.start()
        count = sum(1 for _ in grade(pairs(path, copies=8)))
        _, peak = tracemalloc.get_traced_memory()
        assert count == 8 * 5276
        return {"rows": count, "traced_python_peak_bytes": peak}

    digest = hashlib.sha256()
    for r in grade(pairs(path)):
        fields = (r.status, r.message, r.side, r.offset, r.witness)
        digest.update(json.dumps(fields, separators=(",", ":")).encode() + b"\n")
    _, _, counts = sweep(grade, path)
    assert counts == {"equivalent": 2001, "not_equivalent": 3260, "inconclusive": 11, "parse_failure": 4}
    first, total = [], []
    for _ in range(11):
        f, t, check = sweep(grade, path)
        assert check == counts
        first.append(f)
        total.append(t)
    return {"version": installed, "counts": counts, "verdict_sha256": digest.hexdigest(),
            "first_ns": first, "total_ns": total, "first_median_ms": median(first)/1e6,
            "total_median_ms": median(total)/1e6, "total_p95_ms": max(total)/1e6}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path, help="original example_model_solutions.jsonl file")
    parser.add_argument("--baseline-python", type=Path)
    parser.add_argument("--candidate-python", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--worker", choices=METHODS, help=argparse.SUPPRESS)
    parser.add_argument("--measure", choices=("timing","memory"), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        print(json.dumps(worker(args.worker, args.data, args.measure)))
        return
    if not (args.baseline_python and args.candidate_python and args.output):
        parser.error("supply both installed Python interpreters and --output")
    sha = hashlib.sha256(args.data.read_bytes()).hexdigest()
    assert sha == FILES[FILENAME]
    report = {"source_revision": REV, "input_sha256": sha, "methods": {},
              "python": platform.python_version(), "platform": platform.platform()}
    driver = str(Path(__file__).resolve())
    for method in METHODS:
        exe = (args.candidate_python if method == "stream" else args.baseline_python).resolve()
        runtime = subprocess.check_output([str(exe), "-c", "import platform; print(platform.python_version())"], text=True).strip()
        assert runtime == report["python"]
        command = [str(exe), driver, str(args.data.resolve()), "--worker", method, "--measure"]
        result = {}
        for measure in ("timing", "memory"):
            recorded = subprocess.check_output([*command, measure], text=True, timeout=180)
            result.update(json.loads(recorded))
        report["methods"][method] = result
        print(f"{method:7} {result['first_median_ms']:7.3f} ms first  {result['total_median_ms']:8.3f} ms total  "
              f"{result['traced_python_peak_bytes']/2**20:7.2f} MiB traced peak", flush=True)
    assert len({entry["verdict_sha256"] for entry in report["methods"].values()}) == 1
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
