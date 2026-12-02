"""Measure exact pi grading on intact model responses and symbolic controls."""
import argparse
from collections import Counter
from importlib.metadata import version
import json
from pathlib import Path
import platform
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import sympy as sp

from jsonl import make_workload
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS
from radicals import DECISIONS, exact_latex, final_box
from verimath import Verifier


def grade(python, data, ids):
    run = subprocess.run([python, "-I", "-m", "verimath", "batch", "--completion", data],
                         capture_output=True, timeout=120)
    rows = [json.loads(line) for line in run.stdout.splitlines()]
    summary = json.loads(run.stderr)
    assert run.returncode in (0, 2) and summary["rows"] == len(rows) and summary["invalid_records"] == 0
    assert [r["id"] for r in rows] == ids
    return [row["result"]["status"] for row in rows]


def field(shard, index, baseline):
    with TemporaryDirectory() as directory:
        data = Path(directory) / "questions.jsonl"
        make_workload(shard, data, 1024, index)
        rows = [json.loads(line) for line in data.read_bytes().splitlines()]
        ids = [row["id"] for row in rows]
        before = grade(baseline, data, ids)
        after = grade(sys.executable, data, ids)

    changes, counts, labelled_matches = [], Counter(), []
    for row, old, new in zip(rows, before, after, strict=True):
        if old in DECISIONS and old != new:
            raise AssertionError((row["id"], old, new))
        if new not in DECISIONS or old in DECISIONS:
            continue
        key = exact_latex(row["expected"], allow_pi=True)
        submitted = exact_latex(final_box(row["actual"]), allow_pi=True)
        label = None
        if key is not None and submitted is not None:
            label = sp.simplify(key - submitted).is_zero
            if label is True:
                labelled_matches.append((row, key, submitted))
            if label is not None and label != (new == "equivalent"):
                raise AssertionError((row["id"], key, submitted, new))
        counts[new] += 1
        changes.append(dict(id=row["id"], old=old, new=new, sympy_match=label))
    reassigned = Counter()
    verifier = Verifier(completion=True)
    for row, key, _ in labelled_matches:
        for other, _, submitted in labelled_matches:
            if sp.simplify(key - submitted).is_zero is False:
                verdict = verifier.verify(row["expected"], other["actual"])
                if verdict.equivalent is not False:
                    raise AssertionError((row["id"], other["id"], verdict.status))
                reassigned[verdict.status] += 1
                break
    return dict(rows=len(rows), reassigned=dict(reassigned), previous_decisions=sum(s in DECISIONS for s in before),
                new_decisions=dict(counts), changed=changes)


def scalar():
    # Both engines receive the same literal strings for every comparison.
    inputs = (("pi/5", "2*pi/10", True), ("pi", "3.141592653589793", False),
              ("(pi+sqrt(2))^2", "pi^2+2*sqrt(2)*pi+2", True),
              ("1/(pi*(1+sqrt(2)))", "(sqrt(2)-1)/pi", True),
              ("pi^2", "2*pi", False))
    verifier = Verifier(cache_size=0)

    def sympy_verify(a, b):
        return sp.simplify(sp.sympify(a, rational=True) - sp.sympify(b, rational=True)).is_zero

    result = {}
    for engine, verify in (("verimath", lambda a, b: verifier.verify(a, b).equivalent),
                           ("sympy", sympy_verify)):
        times = []
        for repeat in range(24):
            start = perf_counter_ns()
            results = [verify(a, b) for a, b, _ in inputs]
            elapsed = perf_counter_ns() - start
            assert results == [correct for _, _, correct in inputs]
            if repeat >= 4:
                times.append(elapsed / 1000 / len(inputs))
        result[engine] = dict(median_us=statistics.median(times), p95_us=sorted(times)[18])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=2, type=Path)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    reports = [field(path, i, str(args.baseline_python.absolute())) for i, path in enumerate(args.shards)]
    report = dict(dataset=DATASET, revision=REVISION, shard_sha256=SHARDS, shards=reports,
                  python=platform.python_version(), os=platform.platform(), verimath=version("verimath"),
                  sympy=sp.__version__, scalar=scalar())
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for i, shard in enumerate(reports):
        print("Shard", i, "prior decisions", shard["previous_decisions"], "additional", shard["new_decisions"])
    print("Five-pair workload, microseconds per comparison:", report["scalar"])


if __name__ == "__main__":
    main()
