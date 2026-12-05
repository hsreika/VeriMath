"""Compare installed graders on the pinned development partition and audit every changed verdict."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import statistics
import subprocess
import sys

from choice_conclusions import graded_rows, partitions
from openr1_compare import DECISIONS, HERE, digest
from openr1_full import question_id
from verimath import _native


def compare_development(directory, previous_python, review_path, output, audit, *, audit_withdrawal=None):
    revision, paths, dev = partitions(directory)
    previous = json.loads(subprocess.check_output(
        [previous_python, HERE / "choice_conclusions.py", directory, "--worker"], timeout=600))
    old_counts, new_counts, transitions = Counter(), Counter(), Counter()
    with review_path.open("w", encoding="utf-8") as out:
        for (shard, row, gen, text, _, _, new), old in zip(graded_rows(paths, dev), previous["statuses"], strict=True):
            old_counts[old] += 1
            new_counts[new] += 1
            if old != new:
                transitions[f"{old} -> {new}"] += 1
                if old in DECISIONS or new in DECISIONS:
                    out.write(json.dumps(dict(shard=shard, question_sha256=question_id(row["problem"]).hex(),
                        generation=gen, before=old, after=new, expected=row["answer"], actual=text,
                        problem=row["problem"])) + "\n")
    if old_counts.total() != 440433:
        raise ValueError("development partition size changed")
    checked = Counter()
    fingerprint = sha256()
    with review_path.open(encoding="utf-8") as review:
        for line in review:
            e = json.loads(line)
            check = audit
            if e["before"] in DECISIONS:
                if e["after"] in DECISIONS or audit_withdrawal is None:
                    raise ValueError("previous decision changed")
                check = audit_withdrawal
            try:
                check(e)
            except (ValueError, TypeError) as error:
                raise ValueError(f"review {e['shard']}/{e['question_sha256']}/{e['generation']}") from error
            checked[e["after"]] += 1
            fingerprint.update(line.encode())
    report = dict(dataset_revision=revision, partition="development", count=old_counts.total(),
                  previous_native_sha256=previous["native"], candidate_native_sha256=digest(_native.__file__),
                  before=old_counts, after=new_counts, transitions=transitions, independently_checked=checked,
                  changed_records_sha256=fingerprint.hexdigest())
    output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(checked, old_counts.total())


def time_comparisons(previous_python, examples, controls, rounds=5):
    def measure(exe, engine, cases):
        return json.loads(subprocess.check_output(
            [exe, HERE / "trig.py", "--worker", engine, "--rounds", str(rounds)],
            input=json.dumps(cases).encode(), timeout=180))
    focused = {name: measure(exe, engine, examples) for name, exe, engine in (
        ("previous", previous_python, "verimath"), ("development", sys.executable, "verimath"),
        ("math-verify", sys.executable, "math-verify"))}
    unchanged = {name: measure(exe, "verimath", controls) for name, exe in (
        ("previous", previous_python), ("development", sys.executable))}
    assert focused["development"]["outcomes"] == {"correct": len(examples)}
    assert all(r["outcomes"] == {"correct": len(controls)} for r in unchanged.values())
    return focused, unchanged


def interleaved_scalar_timings(previous_python, controls):
    # Interleave fresh processes to distinguish small scalar differences from clock variation.
    processes = {"previous": [], "development": []}
    for name in ("previous", "development", "development", "previous",
                 "development", "previous", "previous", "development"):
        exe = previous_python if name == "previous" else sys.executable
        worker = HERE / "trig.py"
        result = json.loads(subprocess.check_output(
            [exe, worker, "--worker", "verimath", "--rounds", "51"],
            input=json.dumps(controls).encode(), timeout=120))
        if result["outcomes"] != {"correct": len(controls)}:
            raise ValueError("scalar control changed")
        processes[name].append(result)
    throughput = {name: statistics.median(r["pairs_per_second"] for r in runs)
                  for name, runs in processes.items()}
    return dict(scalar_processes=processes, scalar_median_throughput=throughput)


def run_comparison(description, audit, timings):
    p = argparse.ArgumentParser(description=description)
    p.add_argument("directory", type=Path)
    p.add_argument("--previous-python", type=Path, required=True)
    p.add_argument("--review", type=Path, help="local file for changed development decisions")
    p.add_argument("--timing", action="store_true")
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    if args.timing:
        args.output.write_text(json.dumps(timings(args.previous_python), indent=2) + "\n", encoding="utf-8")
    elif args.review:
        compare_development(args.directory, args.previous_python, args.review, args.output, audit)
    else:
        p.error("provide --review for a development replay")
