"""Measure a counterfactual single-parameter rubric without changing the pinned OpenR1 protocol."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

from choice_conclusions import graded_rows, partitions
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from verimath import Verifier, _native


WORDS = re.compile(r"\\[A-Za-z]+|[A-Za-z]+")
RELATION = re.compile(r"[=<>≤≥≠]|\\(?:le|ge|ne)(?:q|qslant)?(?![A-Za-z])")
MEMBERSHIP = re.compile(r"∈|\\in(?![A-Za-z])|\bin\b")
NAMES = set("sin cos tan arcsin arccos arctan abs log ln sqrt cbrt pi inf in".split())


def parameter(key):
    letters = set()
    for word in WORDS.findall(key):
        if word.startswith("\\") or word in NAMES:
            continue
        if len(word) != 1 or not word.islower() or word in ("e", "i", "x"):
            return None
        letters.add(word)
        if len(letters) > 1:
            return None
    return next(iter(letters), None)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--review", type=Path, required=True, help="local changed development responses")
    args = parser.parse_args()
    revision, paths, dev = partitions(args.directory)
    by_family, names, categories, locators = Counter(), Counter(), Counter(), {}
    fingerprints, changed_questions, graders = sha256(), set(), {}
    total = decisions = eligible = 0
    with args.review.open("w", encoding="utf-8") as review:
        for shard, row, gen, response, choices, _, before in graded_rows(paths, dev):
            total += 1
            if before in DECISIONS:
                decisions += 1
                continue
            if choices:
                continue
            key = row["answer"].strip()
            name = parameter(key)
            if name is None:
                continue
            eligible += 1
            if name not in graders:
                graders[name] = Verifier(variable=name, completion=True, workers=1)
            result = graders[name].verify(row["answer"], response).status
            if result not in DECISIONS:
                continue
            family = ("bare letter" if key == name else "explicit membership" if MEMBERSHIP.search(key)
                      else "equation or inequality" if RELATION.search(key) else "expression")
            q = question_id(row["problem"]).hex()
            by_family[f"{family} / {result}"] += 1
            names[name] += 1
            categories[f"{before} -> {result}"] += 1
            changed_questions.add(q)
            fingerprints.update(f"{shard}:{q}:{gen}:{before}:{result}\n".encode())
            loc = dict(shard=shard, question_sha256=q, generation=gen, parameter=name,
                       family=family, before=before, hypothetical_status=result)
            locators.setdefault(family, {})
            if len(locators[family]) < 4:
                locators[family].setdefault(q, loc)
            review.write(json.dumps(dict(**loc, key=row["answer"], problem=row["problem"], response=response)) + "\n")
    if total != 440433:
        raise ValueError("development partition size changed")
    report = dict(dataset_revision=revision, native_sha256=digest(_native.__file__), partition="development",
                  original_generations=total, original_decisions=decisions, screened_abstentions=eligible,
                  hypothetical_decisions=by_family.total(), distinct_hypothetical_questions=len(changed_questions),
                  by_family=by_family, by_parameter=names, transitions=categories,
                  changed_locators_sha256=fingerprints.hexdigest(),
                  first_distinct_questions={k: list(v.values()) for k, v in locators.items()})
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(total, eligible, by_family)


if __name__ == "__main__":
    main()
