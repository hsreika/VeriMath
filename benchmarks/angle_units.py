"""Replay degree-labelled OpenR1 keys under explicit angle conventions."""
import argparse
from collections import Counter
from fractions import Fraction
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from verimath import Verifier
from openr1_import import digest, grade


DEGREE = r"(?:°|\^\{\\circ\}|\^\\circ|degrees?|\\(?:text|mathrm)\{\s*degrees?\s*\})"
KEY = re.compile(rf"(\d+(?:\.\d+)?)\s*{DEGREE}")
# Independent endpoint reader for the retained records. It recognizes only
# their decimal and pi/n answers and checks the entire remainder of the box.
END = re.compile(rf"(?:(?P<number>\d+(?:\.\d+)?)|\\dfrac\{{\\pi\}}\{{(?P<n>\d+)\}})"
                 rf"\s*(?P<inside>{DEGREE})?\}}\s*(?:\\\)|\\\]|\$)?\s*(?P<outside>degrees?)?\.?\s*")
MODES = {"label_required": ("deg", True), "bare_degrees": ("deg", False), "bare_radians": ("rad", False)}


def read_endpoint(text, key, default, require):
    _, box, tail = text.rpartition(r"\boxed{")
    match = END.fullmatch(tail.strip()) if box else None
    if not match or (match["inside"] and match["outside"]):
        return None
    labelled = match["inside"] or match["outside"]
    if require and not labelled:
        return None
    power = int(match["n"] is not None)
    coefficient = Fraction(1, int(match["n"])) if power else Fraction(match["number"])
    if not labelled and default == "rad":
        coefficient *= 180
        power -= 1
    return coefficient == key and (coefficient == 0 or power == 0)


def scan(files, baseline, work):
    pins = json.loads(Path(__file__).with_name("parallel-jsonl-results.json").read_bytes())
    rows, sources = [], []
    for path, pin in zip(files, pins["field"], strict=True):
        assert digest(path) == pin["input_sha256"]
        outputs = []
        for index, exe in enumerate([baseline, sys.executable]):
            out = work / f"{index}.jsonl"
            summary = grade([exe, "-Im", "verimath", "batch", "--workers", "4"], path, out)
            assert summary["rows"] == pin["rows"]
            outputs.append((digest(out), summary))
        assert outputs[0] == outputs[1], "Existing unconfigured grading changed"
        with path.open("rb") as stream, out.open("rb") as results:
            for line, verdict in zip(stream, results, strict=True):
                item = json.loads(line)
                match = KEY.fullmatch(item["expected"].strip())
                if match:
                    result = json.loads(verdict)
                    assert item["id"] == result["id"] and item["completion"]
                    rows.append((item, Fraction(match[1]), result["result"]["status"]))
        sources.append(dict(shard=pin["shard"], rows=pin["rows"], sha256=pin["input_sha256"],
                            default_output_sha256=outputs[0][0]))
    return rows, sources


def measure(rows):
    pairs = [(row["expected"], row["actual"]) for row, _, _ in rows]
    graders = {name: Verifier(unit=unit, require_unit=require, completion=True, workers=1)
               for name, (unit, require) in MODES.items()}
    report, snapshots = {}, {}
    for name, grader in graders.items():
        statuses, different = [], []
        for row, key, _ in rows:
            result = grader.verify(row["expected"], row["actual"])
            if result.equivalent is not None:
                assert result.equivalent == read_endpoint(row["actual"], key, *MODES[name]), row["id"]
                if not result.equivalent:
                    different.append(row["id"])
            statuses.append(result.status)
        report[name] = dict(statuses=Counter(statuses), different_ids=different, batch_ms=[])
        snapshots[name] = statuses

    for trial in range(12):
        order = list(graders)
        for name in order[trial % len(order):] + order[:trial % len(order)]:
            start = perf_counter_ns()
            results = graders[name].verify_batch(pairs)
            elapsed = (perf_counter_ns() - start) / 1e6
            assert [r.status for r in results] == snapshots[name]
            if trial:
                report[name]["batch_ms"].append(round(elapsed, 3))

    strict = graders["label_required"]
    for item, key, _ in rows:
        for delta, accepted in [(0, True), (1, False), (360, False)]:
            response = f"Final answer: ({(key + delta) / 180}*pi) rad"
            assert strict.verify(item["expected"], response).equivalent is accepted
    return report


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("files", type=Path, nargs=3)
    p.add_argument("--baseline-python", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    old = subprocess.check_output([args.baseline_python, "-Im", "verimath", "--version"], text=True).strip()
    with TemporaryDirectory() as directory:
        rows, sources = scan(args.files, args.baseline_python.resolve(), Path(directory))
    results = measure(rows)
    report = dict(platform=platform.platform(), python=platform.python_version(),
                  baseline=old, candidate=version("verimath"), sources=sources, selected=len(rows),
                  default_statuses=Counter(status for _, _, status in rows),
                  explicit_radian_controls=3*len(rows), rubrics=results)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(f"{len(rows)} angle-labelled references; {3 * len(rows)} exact radian controls")
    for name, data in results.items():
        print(name, dict(data["statuses"]), "median / p95 ms", median(data["batch_ms"]), max(data["batch_ms"]))


if __name__ == "__main__":
    main()
