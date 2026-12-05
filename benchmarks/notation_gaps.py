"""Screen development abstentions for explicit notation and test the effect of deleting TeX layout."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

from choice_conclusions import graded_rows, partitions
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from radicals import final_box
from verimath import _native


LAYOUT = re.compile(r"\\(?:displaystyle|textstyle|quad|qquad|thinspace|medspace|thickspace|negthinspace)(?![A-Za-z])"
                    r"|\\[ ,;:!]|\\(?:mathrm|text)\{\s*~\s*\}")
RELATION = re.compile(r"^([a-z])\s*(?:=|>=|<=|<|>|\\(?:leq?|geq?|in)\b|[∈≥≤])")
PLUS_MINUS = re.compile(r"^(?:±|\\pm(?![a-z]))\s*\S")
CHOICE_OF_VALUES = re.compile(r"\\text\s*\{\s*or\s*\}|\s+or\s+", re.I)
UNIT = re.compile(r"(?:\\(?:text|mathrm)\s*\{[^{}]{1,28}\}|\\%|%| (?:cm|mm|meters|seconds|kg))\s*$")
MATRIX = re.compile(r"\\begin\{(?:[bp]matrix|matrix|smallmatrix)\}")
MISSING_POWER = re.compile(r"\\mathrm\{~\}\s*\^")
SQUARES = "18f88a1234e8cb5c"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    revision, paths, dev = partitions(args.directory)
    families, changes, locations, tokens = Counter(), Counter(), Counter(), Counter()
    changed_questions, witnesses, fingerprint = set(), [], sha256()
    eligible = total = decisions = 0
    for shard, row, generation, text, choices, grader, before in graded_rows(paths, dev):
        total += 1
        if before in DECISIONS:
            decisions += 1
            continue
        if choices:
            continue
        raw_key = row["answer"]
        key = raw_key.strip()
        key_after = LAYOUT.sub(" ", raw_key)
        k = RELATION.match(key)
        plus, disjunction, matrix, unit = PLUS_MINUS.match(key), CHOICE_OF_VALUES.search(key), MATRIX.search(key), UNIT.search(key)
        tail = text.rpartition(r"\boxed{")[2] if r"\boxed{" in text else ""
        if key_after == raw_key and not any((k, plus, disjunction, matrix, unit, LAYOUT.search(tail))):
            continue
        box = final_box(text)
        if box is not None:
            body = box.strip()
            other = RELATION.match(body)
            if k and other and k[1] == other[1] and k[1] != "x":
                families["same named variable and explicit relation"] += 1
            if plus and PLUS_MINUS.match(body):
                families["two leading plus-minus signs"] += 1
            if disjunction and CHOICE_OF_VALUES.search(body):
                families["two explicit disjunctions"] += 1
            if matrix and MATRIX.search(body):
                families["two matrix environments"] += 1
            if unit and UNIT.search(body) and not re.fullmatch(r"\\(?:text|mathrm)\{[^{}]*\}", key):
                families["two possible explicit units"] += 1
        newtext = text
        if box is not None and (body_after := LAYOUT.sub(" ", box)) != box:
            start = text.rindex(r"\boxed{") + len(r"\boxed{")
            if text[start:start+len(box)] != box:
                raise ValueError("could not identify the terminal payload")
            newtext = text[:start] + body_after + text[start+len(box):]
        if key_after == raw_key and newtext == text:
            continue
        eligible += 1
        after = grader.verify(key_after, newtext).status
        if after not in DECISIONS:
            continue
        group = ("empty upright span with exponent" if MISSING_POWER.search(key)
                 else "empty upright span without exponent" if r"\mathrm{~}" in key else "other layout")
        changes[f"{group} / {after}"] += 1
        location = ("both" if key_after != raw_key and newtext != text
                    else "reference" if key_after != raw_key else "submission")
        locations[f"{location} / {after}"] += 1
        tokens.update(set(LAYOUT.findall(raw_key)) | set(LAYOUT.findall(box or "")))
        q = question_id(row["problem"]).hex()
        changed_questions.add(q)
        fingerprint.update(f"{shard}:{q}:{generation}:{before}:{after}\n".encode())
        if q.startswith(SQUARES):
            witnesses.append(dict(shard=shard, question_sha256=q, generation=generation,
                                  original_key=raw_key, altered_key=key_after, submitted_box=box,
                                  original_status=before, hypothetical_status=after))
    if total != 440433:
        raise ValueError("development partition size changed")
    if not witnesses or any(w["hypothetical_status"] != "not_equivalent" for w in witnesses):
        raise ValueError("the expected counterexample was not reproduced")
    report = dict(dataset_revision=revision, native_sha256=digest(_native.__file__), partition="development",
                  generations=total, original_decisions=decisions, paired_notation_screens=families,
                  layout=dict(eligible_abstentions=eligible, hypothetical_decisions=changes.total(),
                              distinct_changed_questions=len(changed_questions), outcomes=changes,
                              side=locations, tokens=tokens, changed_locators_sha256=fingerprint.hexdigest(),
                              squares_counterexample=witnesses))
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(total, decisions, changes.total(), len(changed_questions))


if __name__ == "__main__":
    main()
