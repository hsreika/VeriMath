"""Audit automatic finite-set comparisons on the complete pinned development partition."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

import sympy as sp

from choice_conclusions import graded_rows, partitions
from functions_milestone_review import scalar
from openr1_compare import DECISIONS, HERE, digest
from openr1_full import question_id
from radicals import final_box
from verimath import _native


def timings(previous_python):
    from finite_set_operations import tex_set
    cases = []
    for i in range(-4, 4):
        a = [Fraction(i, 2), Fraction(i + 3, 2), Fraction(i + 5, 2)]
        for b in (a[::-1], a + a[:1], a[:2], a + [11]):
            # Keep order and repetitions in the submission. The comparison
            # label is independent of either parser and the rendering order.
            answer = r"\{" + ",".join(map(str, b)) + r"\}"
            cases.append((tex_set(a), answer, set(a) == set(b)))
    controls = [(f"{n}/4", f"{2*n}/{8}", True) for n in range(1, 17)]
    controls += [(f"({n}+x)^2", f"x^2+{2*n}x+{n*n+1}", False) for n in range(1, 17)]
    def run(exe, engine, rows):
        return json.loads(subprocess.check_output([exe, HERE / "trig.py", "--worker", engine, "--rounds", "5"],
                                                  input=json.dumps(rows).encode(), timeout=180))
    results = {name: run(exe, engine, cases) for name, exe, engine in (
        ("previous", previous_python, "verimath"), ("development", sys.executable, "verimath"),
        ("math-verify", sys.executable, "math-verify"))}
    plain = {name: run(exe, "verimath", controls) for name, exe in (
        ("previous", previous_python), ("development", sys.executable))}
    assert results["development"]["outcomes"] == {"correct": len(cases)}
    assert all(r["outcomes"] == {"correct": len(controls)} for r in plain.values())
    return dict(rows=len(cases), positive=sum(eq for _, _, eq in cases), rounds=5,
                corpus_sha256=sha256(json.dumps(cases).encode()).hexdigest(), cases=results, unchanged_controls=plain)


def read_set(text):
    text = text.strip()
    if text in ("∅", r"\emptyset", r"\varnothing"):
        return set()
    text = re.sub(r"\\(?:left|right)\s*(?=\\[{}])", "", text)
    if not (text.startswith(r"\{") and text.endswith(r"\}")):
        raise ValueError("expected a set in visible braces")
    body = text[2:-2].strip()
    if not body:
        return set()
    parts = body.split(",")
    if len(parts) < 2:
        raise ValueError("ambiguous singleton")
    return {sp.simplify(scalar(p.strip())) for p in parts}


def same_members(a, b):
    # Prove membership in each direction. Handle algebraic identities even
    # when SymPy stores the two constants with different expression trees.
    for left, right in ((a, b), (b, a)):
        for x in left:
            comparisons = [sp.simplify(x - y).is_zero for y in right]
            if True in comparisons:
                continue
            if None in comparisons:
                raise ValueError("undecided independent comparison")
            return False
    return True


def audit(entry):
    value = final_box(entry["actual"])
    if value is None:
        raise ValueError("expected a single visible terminal box for independent review")
    expected = read_set(entry["expected"])
    submitted = read_set(value)
    if same_members(expected, submitted) != (entry["after"] == "equivalent"):
        raise ValueError("independent member comparison disagreed")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    p.add_argument("--previous-python", type=Path, required=True)
    p.add_argument("--review", type=Path, help="local file for changed development decisions")
    p.add_argument("--timing", action="store_true", help="run the focused synthetic benchmark only")
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    if args.timing:
        args.output.write_text(json.dumps(timings(args.previous_python), indent=2) + "\n", encoding="utf-8")
        return
    if not args.review:
        p.error("provide a local --review file for the development comparison")
    revision, paths, dev = partitions(args.directory)
    previous = json.loads(subprocess.check_output(
        [args.previous_python, HERE / "choice_conclusions.py", args.directory, "--worker"], timeout=600))
    old_counts, new_counts, transitions = Counter(), Counter(), Counter()
    with args.review.open("w", encoding="utf-8") as out:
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
    with args.review.open(encoding="utf-8") as review:
        for line in review:
            e = json.loads(line)
            if e["before"] in DECISIONS or e["after"] not in DECISIONS:
                raise ValueError("previous decision changed")
            try:
                audit(e)
            except (ValueError, TypeError) as error:
                raise ValueError(f"review {e['shard']}/{e['question_sha256']}/{e['generation']}") from error
            checked[e["after"]] += 1
            fingerprint.update(line.encode())
    report = dict(dataset_revision=revision, partition="development", count=old_counts.total(),
                  previous_native_sha256=previous["native"], candidate_native_sha256=digest(_native.__file__),
                  before=old_counts, after=new_counts, transitions=transitions, independently_checked=checked,
                  changed_records_sha256=fingerprint.hexdigest())
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(checked, old_counts.total())


if __name__ == "__main__":
    main()
