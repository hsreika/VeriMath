"""Compare installed graders on the pinned development partition and audit every changed verdict."""
from collections import Counter
from hashlib import sha256
import json
import subprocess

from choice_conclusions import graded_rows, partitions
from openr1_compare import DECISIONS, HERE, digest
from openr1_full import question_id
from verimath import _native


def compare_development(directory, previous_python, review_path, output, audit):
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
    output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(checked, old_counts.total())
