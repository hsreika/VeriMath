"""Compare complete development-partition generations, independently checking new choice decisions."""
import argparse
from collections import Counter
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

from openr1_choices import terminal_label
from openr1_compare import DECISIONS, HERE, digest, verified_partition
from openr1_full import question_id
from openr1_gaps import development_rows
from verimath import Verifier, _native
from verimath.openr1 import _choices


def partitions(directory):
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    baseline = json.loads((HERE / "functions-milestone-replay.json").read_bytes())
    paths, development = verified_partition(directory, manifest, baseline)
    return manifest["revision"], paths, development


def graded_rows(paths, development):
    graders = {}
    for shard, path in enumerate(paths):
        for row in development_rows(path, shard, development):
            key = row["answer"]
            alphabet = _choices(row["problem"], key) if row["question_type"] == "MCQ" else None
            if alphabet not in graders:
                graders[alphabet] = Verifier(completion=True, choices=alphabet, workers=1)
            grader = graders[alphabet]
            for gen, text in enumerate(row["generations"]):
                yield shard, row, gen, text, alphabet, grader, grader.verify(key, text).status


def audit(row, gen, text, alphabet, grader, before, after):
    if after not in DECISIONS or before != "inconclusive" or not alphabet:
        raise ValueError(f"unexpected transition {before} -> {after}")
    label = terminal_label(text, alphabet)
    key = terminal_label(row["answer"], alphabet)
    if not key or not label or (key == label) != (after == "equivalent"):
        raise ValueError("disagreement with independently read reference and submission")
    other = alphabet[(alphabet.index(label) + 1) % len(alphabet)]
    head, marker, final = text.partition("</think>")
    if not marker:
        head, final = "", text
    conflict = head + marker + "\nFinal answer: " + other + ".\n" + final
    if (grader.verify(label, text).equivalent is not True
            or grader.verify(other, text).equivalent is not False
            or grader.verify(label, conflict).equivalent is not None):
        raise ValueError("positive, negative or conflicting-answer control failed")
    return dict(question_sha256=question_id(row["problem"]).hex(), generation=gen,
                text_sha256=sha256(text.encode()).hexdigest(), key=key, submitted=label, status=after)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--worker", action="store_true")
    parser.add_argument("--statement-screen", action="store_true", help="count explicit headings on current abstentions")
    parser.add_argument("--previous-python", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--review", type=Path, help="optional local file with development prompts and answers")
    args = parser.parse_args()
    revision, paths, development = partitions(args.directory)
    rows = graded_rows(paths, development)
    if args.statement_screen:
        if not args.output:
            parser.error("supply --output for the statement-heading screen")
        heads = Counter()
        readable = count = 0
        for _, _, _, text, alphabet, _, status in rows:
            count += 1
            if status in DECISIONS or not alphabet or not terminal_label(text, alphabet):
                continue
            readable += 1
            visible = text.rsplit("</think>", 1)[-1]
            lead, box, _ = visible.rpartition(r"\boxed{")
            if not box:
                continue
            lead = lead.rstrip()
            for tag in (r"\(", r"\[", "$$", "$"):
                if lead.endswith(tag):
                    lead = lead[:-len(tag)].rstrip()
                    break
            if lead:
                line = lead.splitlines()[-1].strip().lower()
                heading = re.sub(r"^(?:thus|therefore|hence|so),\s*", "", line).rstrip(":").strip()
                if heading in ("the correct statement is", "the correct proposition is", "the correct conclusion is"):
                    heads[heading] += 1
        if count != 440433:
            raise ValueError("incorrect development population")
        args.output.write_text(json.dumps(dict(revision=revision, native_sha256=digest(_native.__file__),
            partition="development", generations=count, readable_choice_abstentions=readable,
            terminal_box_headings=heads), indent=2) + "\n", encoding="utf-8")
        return
    if args.worker:
        print(json.dumps(dict(native=digest(_native.__file__), statuses=[r[-1] for r in rows])))
        return
    if not args.previous_python or not args.output:
        parser.error("supply --previous-python and --output")
    previous = json.loads(subprocess.check_output([args.previous_python, __file__, args.directory, "--worker"],
                                                  timeout=600))
    before_counts, after_counts, changes = Counter(), Counter(), Counter()
    reviewed = []
    with ExitStack() as stack:
        raw = stack.enter_context(args.review.open("w", encoding="utf-8")) if args.review else None
        for (shard, row, gen, text, alphabet, grader, after), before in zip(rows, previous["statuses"], strict=True):
            before_counts[before] += 1
            after_counts[after] += 1
            if before != after:
                result = dict(shard=shard, **audit(row, gen, text, alphabet, grader, before, after))
                changes[f"{before} -> {after}"] += 1
                reviewed.append(result)
                if raw:
                    raw.write(json.dumps(dict(**result, problem=row["problem"], actual=text)) + "\n")
    if before_counts.total() != 440433:
        raise ValueError("incorrect development population")
    report = dict(revision=revision, partition="development", generations=before_counts.total(),
                  baseline_native_sha256=previous["native"], candidate_native_sha256=digest(_native.__file__),
                  baseline=before_counts, candidate=after_counts, changed=changes, independent_checks=len(reviewed),
                  changes_sha256=sha256(json.dumps(reviewed, sort_keys=True).encode()).hexdigest(),
                  changed_by_shard=Counter(r["shard"] for r in reviewed),
                  positive_controls=len(reviewed), negative_controls=len(reviewed), conflict_controls=len(reviewed))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(report["changed"], report["generations"])


if __name__ == "__main__":
    main()
