"""Measure the effect of an extra interval rubric on ungraded development responses."""
import argparse
from collections import Counter
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re

from lark.exceptions import LarkError
import sympy as sp

from choice_conclusions import partitions
from functions_milestone_review import scalar
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from openr1_gaps import development_rows
from quadratic_boundaries import parse_intervals
from radicals import final_box
from verimath import Verifier, _native


def mentions_infinity(text):
    return "," in text and any(marker in text for marker in (r"\infty", "∞", "inf"))


def endpoint(text):
    point = text.strip()
    if re.fullmatch(r"[+-]?\s*(?:\\infty|∞|inf)", point):
        return -sp.oo if point.startswith("-") else sp.oo
    return scalar(point)


@lru_cache(maxsize=2048)
def intervals(text):
    # In a declared real-interval rubric "x in I" specifies the set I.
    text = re.sub(r"^x\s*(?:\\in(?![a-zA-Z])|∈)\s*", "", text.strip())
    return parse_intervals(text.replace("∪", r"\cup"), endpoint)


def compare_endpoints(key, box):
    try:
        a, b = intervals(key), intervals(box)
        delta = a.symmetric_difference(b)
    except (LarkError, TypeError, ValueError):
        return "outside independent grammar"
    if delta.is_empty is True:
        return "equivalent"
    if delta.is_empty is False:
        return "not_equivalent"
    return "outside independent grammar"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    revision, paths, dev = partitions(args.directory)
    auto = Verifier(completion=True, workers=1)
    rubric = Verifier(completion=True, answer_type="interval", workers=1)
    selected, questions, outcomes, independent = 0, set(), Counter(), Counter()
    total = 0
    fingerprint = sha256()
    witnesses = {}
    # These selected counterexamples are discussed in the report. They are not a random sample.
    source_examples = {"cd5ef74d8bf4", "026249c05a44", "c7c923d48d72"}
    for shard, path in enumerate(paths):
        for row in development_rows(path, shard, dev):
            total += len(row["generations"])
            key = row["answer"].strip()
            if row["question_type"] == "MCQ" or not mentions_infinity(key):
                continue
            for gen, text in enumerate(row["generations"]):
                box = final_box(text)
                if not box or not mentions_infinity(box) or auto.verify(key, text).status in DECISIONS:
                    continue
                selected += 1
                status = rubric.verify(key, text).status
                if status not in DECISIONS:
                    continue
                independent_status = compare_endpoints(key, box)
                if independent_status in DECISIONS and independent_status != status:
                    raise ValueError("independent interval comparison disagrees")
                q = question_id(row["problem"]).hex()
                questions.add(q)
                outcomes[status] += 1
                independent[f"{status} / {independent_status}"] += 1
                fingerprint.update(f"{shard}:{q}:{gen}:{status}:{independent_status}\n".encode())
                if q[:12] in source_examples and status == "not_equivalent":
                    witnesses.setdefault(q, dict(shard=shard, generation=gen, key=key, submitted=box))
    if total != 440433 or len(witnesses) != len(source_examples):
        raise ValueError("development population or documented witnesses changed")
    args.output.write_text(json.dumps(dict(revision=revision, partition="development",
        generations=total, native_sha256=digest(_native.__file__), selected_abstentions=selected,
        hypothetical=outcomes, distinct_questions=len(questions), independent=independent,
        records_sha256=fingerprint.hexdigest(), reviewed_mismatches=witnesses), indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
