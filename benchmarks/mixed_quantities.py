"""Replay original mixed-number quantity answers and exact unit-conversion controls."""
import argparse
from collections import Counter
from fractions import Fraction as F
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from time import perf_counter_ns

from mixed_numbers import field, mixed
from units import REQUEST

# Unit, independent solution, and the two final submissions transcribed from each question.
# A single choice letter denotes an option, which the numeric rubric cannot grade.
# Magnitudes below are expressed in the key's unit, including submissions that omit it.
PUMP_RATE = F(1, 3) + F(1, 4) + F(1, 6)
REVIEW = {
    (0, 580): ("min", 120 / F(11, 2), ("240/11", "240/11")),
    (0, 3399): ("h", F(1, 2) + (1 - PUMP_RATE / 2) / (F(1, 3) + F(1, 6)), ("7/4", "7/4")),
    (0, 5138): ("percent", 100 * F(90, 100) * F(85, 100), ("A", "A")),
    (0, 6432): ("cm", F(2**2 + 1, 2), ("B", "B")),
    (0, 6986): ("km", 150 - 40 - 25 - F(2, 3) * (40 + 25), ("125/3", "125/3")),
    (0, 7291): ("percent", 100 * (1 - 1 / F(3, 2)), ("100/3", "100/3")),
    (0, 9860): ("h", 1 / (F(2, 3) - F(1, 4)), ("D", "D")),
    (0, 10137): ("h", 1 / (3 * F(1, 3) - F(1, 6) - F(1, 5) - F(1, 4)), ("60/23", "60/23")),
    (1, 7422): ("min", 300 / F(11, 2), ("600/11", "600/11")),
    (19, 502): ("min", 2 / (F(3, 12) - F(1, 7)) - 12, ("20/3", "20/3")),
}
CONVERT = {"min": ("s", 60), "h": ("min", 60), "percent": ("ratio", F(1, 100)),
           "cm": ("mm", 10), "km": ("m", 1000)}
MODES = ("unit", "mixed_number", "normalized_key", "combined")


def select(paths):
    manifest = json.loads(Path(__file__).with_name("mixed-numbers-results.json").read_bytes())
    hashes = {tuple(row["id"]): row["actual_sha256"] for row in manifest["rows"]}
    rows = []
    for row in field(paths, include_problem=True):
        problem = row.pop("problem")
        index = tuple(row["id"][:2])
        if not (REQUEST.search(problem) or re.search(r"\bwhat percentage\b", problem, re.I) or index == (0, 3399)):
            continue
        unit, solution, submitted = REVIEW[index]
        text = submitted[row["id"][-1]]
        assert hashes[tuple(row["id"])] == row["actual_sha256"] and mixed(row["expected"]) == solution
        rows.append({**row, "unit": unit, "key": str(solution), "submitted": text,
                     "label": None if text.isalpha() else F(text) == solution})
    assert len(rows) == 2 * len(REVIEW) and {tuple(r["id"][:2]) for r in rows} == REVIEW.keys()
    return rows


def controls(rows):
    cases = []
    for row in rows:
        if row["id"][-1]:
            continue
        other, factor = CONVERT[row["unit"]]
        key = F(row["key"])
        for actual, label, kind in [
            (f"{key * factor} {other}", True, "converted"),
            (f"{row['expected']} {row['unit']}", True, "mixed_quantity"),
            (f"{key} {other}", False, "wrong_scale"),
            (f"{row['expected']} kg", False, "wrong_dimension"),
            (row["expected"], None, "missing_unit"),
        ]:
            cases.append({**row, "actual": actual, "label": label, "kind": kind, "required": True})
    return cases


def measure(mode, groups):
    from verimath import Verifier

    graders = {}
    def prepare_call(row):
        options = {}
        if mode != "mixed_number":
            options = {"unit": row["unit"], "require_unit": row.get("required", False)}
        if mode in ("combined", "mixed_number"):
            options["answer_type"] = "mixed_number"
        identity = tuple(options.items())
        if identity not in graders:
            graders[identity] = Verifier(completion=True, **options)
        key = row["key"] if mode == "normalized_key" else row["expected"]
        return graders[identity], key, row["actual"]

    def sweep(calls):
        return [grader.verify(key, text).equivalent for grader, key, text in calls]

    workloads = {name: [prepare_call(row) for row in rows] for name, rows in groups.items()}

    report = {"version": version("verimath")}
    for name, rows in groups.items():
        observed = sweep(workloads[name])
        counts = Counter()
        for r, decision in zip(rows, observed, strict=True):
            if decision is None:
                counts["abstained"] += 1
            elif decision == r["label"]:
                counts["accepted_match" if decision else "rejected_difference"] += 1
            else:
                counts["unexpected_decision"] += 1
        report[name] = {"counts": counts, "decisions": observed}
    times = []
    for _ in range(51):
        start = perf_counter_ns()
        decisions = sweep(workloads["field"])
        times.append(perf_counter_ns() - start)
        assert decisions == report["field"]["decisions"]
    report.update(samples_ns=times, median_ms=median(times) / 1e6, p95_ms=sorted(times)[48] / 1e6)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=3)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    rows = select(args.shards)
    groups = {"field": rows, "controls": controls(rows)}
    raw = json.dumps(groups, ensure_ascii=False).encode()
    result = {"python": platform.python_version(), "platform": platform.platform(), "cpu": platform.processor(),
              "input_sha256": hashlib.sha256(raw).hexdigest(),
              "rows": [{k: v for k, v in r.items() if k != "actual"} for r in rows], "modes": {}}
    for mode in MODES:
        exe = sys.executable if mode == "combined" else args.baseline_python
        proc = subprocess.run([str(exe), __file__, "--measure", mode], input=raw, capture_output=True, timeout=90)
        if proc.returncode:
            raise RuntimeError(proc.stderr.decode(errors="replace")[-1500:])
        info = json.loads(proc.stdout)
        assert info["version"] == ("0.1.0rc35" if mode == "combined" else "0.1.0rc34")
        result["modes"][mode] = info
        print(mode, info["field"]["counts"], f"{info['median_ms']:.3f} ms per 20 responses", flush=True)
    combined = result["modes"]["combined"]
    assert not combined["field"]["counts"].get("unexpected_decision")
    assert combined["controls"]["decisions"] == [r["label"] for r in groups["controls"]]
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--measure"]:
        print(json.dumps(measure(sys.argv[2], json.load(sys.stdin.buffer))))
    else:
        main()
