"""Replay GSM8K with an explicit, independently calculated final-answer review policy."""
import argparse
from collections import Counter
from decimal import Decimal
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from check_labels import native, unpack, write_rows
from gsm8k import FILES, REV, load_data, payload


def measure(directory):
    data = load_data(directory)  # Verifies the input hashes, keys and decidable source labels.
    decisions = {True: "equivalent", False: "not_equivalent", None: "review"}
    agreements = {True: "correct_accept", False: "correct_reject", None: "correct_review"}
    expected = Counter()
    wrong_with_tolerance = []
    for line, (key, submitted, _, truth) in enumerate(data, 1):
        expected[agreements[truth]] += 1
        if truth is False and abs(Decimal(payload(key)) - Decimal(payload(submitted))) <= 1:
            wrong_with_tolerance.append(line)

    with TemporaryDirectory() as temp:
        path = Path(temp) / "reviewed.jsonl"
        write_rows(path, (dict(id=i, expected=a, actual=b, expected_decision=decisions[truth])
                          for i, (a, b, _, truth) in enumerate(data, 1)))
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        timings = []
        for trial in range(12):
            start = perf_counter_ns()
            result = native(path, ["--gsm8k"])
            elapsed = (perf_counter_ns() - start) / 1e6
            issues, exact, code = unpack(result)
            assert code == 0 and not issues and exact == {"rows": len(data), "counts": expected}
            if trial:
                timings.append(elapsed)
        issues, relaxed, code = unpack(native(path, ["--gsm8k", "--abs-tol", "1"]))
        assert code == 1 and [r["line"] for r in issues] == wrong_with_tolerance
        assert all(r["id"] == r["line"] and r["finding"] == "false_accept"
                   and r["expected_decision"] == "not_equivalent" for r in issues)
        relaxed_counts = expected.copy()
        relaxed_counts["false_accept"] = len(wrong_with_tolerance)
        relaxed_counts["correct_reject"] -= len(wrong_with_tolerance)
        assert relaxed == {"rows": len(data), "counts": relaxed_counts}
    return {"verimath": version("verimath"), "python": platform.python_version(), "os": platform.platform(),
            "cpu": platform.processor(), "source_revision": REV, "source_sha256": FILES,
            "labelled_input_sha256": digest, "exact": exact, "absolute_tolerance_one": relaxed,
            "exact_ms": {"samples": timings, "median": median(timings), "p95": max(timings)}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gsm8k_directory", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = measure(args.gsm8k_directory)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Exact grading: {report['exact']['counts']}")
    print(f"Tolerance of one: {report['absolute_tolerance_one']['counts']}")
    print(f"Exact run: {report['exact_ms']['median']:.2f} ms median, {report['exact_ms']['p95']:.2f} ms p95")
