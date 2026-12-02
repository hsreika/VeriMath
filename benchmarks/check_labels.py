"""Check label reports against independent arithmetic and time the file-to-report workflow."""
import argparse
from collections import Counter
from decimal import Decimal
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from gsm8k import FILES, REV, load_data, payload


COMMAND = [sys.executable, "-Im", "verimath"]
AGREEMENT = {"correct_accept", "correct_reject"}


def category(label, decision):
    if decision is None:
        return "ungraded_correct" if label else "ungraded_incorrect"
    if decision:
        return "correct_accept" if label else "false_accept"
    return "false_reject" if label else "correct_reject"


def write_rows(path, rows):
    with path.open("w", encoding="utf-8", newline="\n") as out:
        for row in rows:
            out.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n")


def native(path, flags):
    p = subprocess.run([*COMMAND, "check-labels", *flags, str(path)], capture_output=True, timeout=90)
    if p.returncode not in (0, 1):
        raise RuntimeError(p.stderr.decode())
    return p.stdout, p.stderr, p.returncode


def batch_and_join(path, flags, labels):
    # Give this baseline the labels in memory before timing. It performs the
    # same file grading, then joins each ordinary batch result to its label.
    p = subprocess.run([*COMMAND, "batch", *flags, str(path)], capture_output=True, check=True, timeout=90)
    counts, issues = Counter(), bytearray()
    for raw, label in zip(p.stdout.splitlines(), labels, strict=True):
        row = json.loads(raw)
        status = row["result"]["status"]
        finding = category(label, {"equivalent": True, "not_equivalent": False}.get(status))
        counts[finding] += 1
        if finding not in AGREEMENT:
            row.update(is_correct=label, finding=finding)
            issues.extend(json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode() + b"\n")
    return bytes(issues), json.dumps(dict(rows=len(labels), counts=counts)).encode(), int(bool(issues))


def unpack(result):
    rows, summary, code = result
    return [json.loads(line) for line in rows.splitlines()], json.loads(summary), code


def gsm8k_run(work, data):
    path = work / "reviewed.jsonl"
    write_rows(path, (dict(id=i, expected=a, actual=b, is_correct=label)
                      for i, (a, b, label, _) in enumerate(data, 1)))
    labels = [label for _, _, label, _ in data]
    reports = {}
    for tolerance in (0, 1):
        flags = ["--gsm8k"] + (["--abs-tol", str(tolerance)] if tolerance else [])
        oracle = []
        for a, b, label, _ in data:
            number = payload(b)
            equal = None if number is None else abs(Decimal(payload(a)) - Decimal(number)) <= tolerance
            oracle.append(category(label, equal))
        issues, summary, code = unpack(native(path, flags))
        assert summary == {"rows": len(data), "counts": Counter(oracle)}
        assert [(r["line"], r["finding"]) for r in issues] == [
            (i, f) for i, f in enumerate(oracle, 1) if f not in AGREEMENT]
        assert code == 1
        reports[str(tolerance)] = summary
    flags = ["--gsm8k"]
    methods = {"check_labels": lambda: native(path, flags),
               "batch_and_python_join": lambda: batch_and_join(path, flags, labels)}
    samples = {name: [] for name in methods}
    reference = unpack(native(path, flags))
    for trial in range(12):
        names = list(methods)
        if trial % 2:
            names.reverse()
        for name in names:
            start = perf_counter_ns()
            result = methods[name]()
            elapsed = (perf_counter_ns() - start) / 1e6
            assert unpack(result) == reference
            if trial:
                samples[name].append(elapsed)
    return dict(rows=len(data), bytes=path.stat().st_size, sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                rubric=reports, timings={name: dict(samples_ms=x, median_ms=median(x), p95_ms=max(x))
                                        for name, x in samples.items()})


def openr1_run(work, inputs):
    pins = json.loads(Path(__file__).with_name("sized-parentheses-results.json").read_bytes())
    reviewed_ids = ["3871194c-8e7b-58c8-be0a-62546ca7a299", "0543b6b7-9eb9-52ea-b6d7-f863da7ebe01"]
    examples = []
    for path, pin, uid in zip(inputs, pins["field"][:2], reviewed_ids, strict=True):
        with path.open("rb") as stream:
            assert hashlib.file_digest(stream, "sha256").hexdigest() == pin["input_sha256"]
        case, = [r for r in pin["reviewed"] if r["id"] == uid]
        with path.open("rb") as stream:
            row = next(json.loads(raw) for i, raw in enumerate(stream, 1) if i == case["line"])
        assert row["id"] == uid and row["expected"] == case["expected"]
        control = "0.38" if pin["shard"] == 0 else "60*(1+x/100)^10"
        examples.extend([{**row, "is_correct": True}, {**row, "id": uid + "-control",
                         "actual": "Final answer: " + control, "is_correct": False}])
    report = {}
    path = work / "openr1-reviewed.jsonl"
    for name in ("original", "corrected"):
        if name == "corrected":
            for row, key in zip(examples, ["(99/100)^99"] * 2 + ["6*(1+x/100)^10"] * 2, strict=True):
                row["expected"] = key
        write_rows(path, examples)
        issues, summary, code = unpack(native(path, []))
        expected = ({"correct_reject": 1, "false_reject": 2, "false_accept": 1}
                    if name == "original" else {"correct_accept": 2, "correct_reject": 2})
        assert summary == {"rows": 4, "counts": expected} and code == int(name == "original")
        report[name] = dict(summary=summary, exit_code=code, issues=[(r["id"], r["finding"]) for r in issues])
    return dict(revision=pins["revision"], reviewed_ids=reviewed_ids, reports=report)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gsm8k_directory", type=Path)
    parser.add_argument("openr1_shards", nargs=2, type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    data = load_data(args.gsm8k_directory)
    with TemporaryDirectory() as temp:
        root = Path(temp)
        report = dict(verimath=version("verimath"), python=platform.python_version(), os=platform.platform(),
                      gsm8k_revision=REV, gsm8k_files=FILES, gsm8k=gsm8k_run(root, data),
                      openr1=openr1_run(root, args.openr1_shards))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for tol, summary in report["gsm8k"]["rubric"].items():
        print(f"GSM8K tolerance {tol}: {summary['counts']}")
    for name, timing in report["gsm8k"]["timings"].items():
        print(f"{name}: {timing['median_ms']:.2f} ms median, {timing['p95_ms']:.2f} ms p95")
    for name, result in report["openr1"]["reports"].items():
        print(f"OpenR1 {name}: {result['summary']['counts']} (exit {result['exit_code']})")


if __name__ == "__main__":
    main()
