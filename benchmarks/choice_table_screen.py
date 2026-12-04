"""Count explicit option judgments in development abstentions with a single readable terminal choice."""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re

from choice_conclusions import graded_rows, partitions
from openr1_choices import terminal_label
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from verimath import _native


CLAIM = (r"(?:(?i:option|choice|statement|proposition)\s+)?(?:\*\*)?(?P<label>[A-Z])(?:\*\*)?"
         r"\s+(?i:is)\s+(?P<judgment>(?i:correct|incorrect|true|false))")
MENTION = re.compile(r"(?<!\w)" + CLAIM + r"\b")
SENTENCE = re.compile(r"(?:[-*]\s+)?(?:(?i:thus|therefore|hence|so),\s+)?" + CLAIM + r"[.!]?")


def classify(matches, alphabet, submitted):
    positive, negative = set(), set()
    for match in matches:
        if match and match["label"] in alphabet:
            group = positive if match["judgment"].lower() in ("true", "correct") else negative
            group.add(match["label"])
    if not positive and not negative:
        return None
    if positive & negative:
        return "contradictory"
    if len(positive) > 1:
        return "multiple affirmed"
    if not positive:
        return "no affirmative"
    if positive != {submitted}:
        return "different from box"
    return "complete alphabet" if positive | negative == set(alphabet) else "incomplete alphabet"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    revision, paths, dev = partitions(args.directory)
    counts, questions = Counter(), defaultdict(set)
    witnesses, locators = {}, sha256()
    total = decisions = 0
    for shard, row, generation, text, alphabet, _, status in graded_rows(paths, dev):
        total += 1
        if status in DECISIONS:
            decisions += 1
            continue
        if not alphabet or not (label := terminal_label(text, alphabet)):
            continue
        visible = text.rsplit("</think>", 1)[-1].strip()
        prior, marker, _ = visible.rpartition(r"\boxed{")
        if not marker:
            continue
        sentences = re.split(r"(?:\n+|(?<=[.!?])\s+)", prior)
        for scope, matches in [("mentions", MENTION.finditer(prior)),
                               ("whole sentences", (SENTENCE.fullmatch(s.strip()) for s in sentences))]:
            family = classify(matches, alphabet, label)
            if family is None:
                continue
            key = scope + " / " + family
            q = question_id(row["problem"]).hex()
            counts[key] += 1
            questions[key].add(q)
            locators.update(f"{shard}:{q}:{generation}:{key}:{label}\n".encode())
            witness = ((q.startswith("c1752da2e18f4536") and family == "different from box")
                       or (q.startswith("25b811a915cad2") and family == "complete alphabet"))
            if scope == "whole sentences" and witness:
                witnesses.setdefault(q, dict(shard=shard, generation=generation, key=row["answer"],
                                             submitted=label, category=family))
    if total != 440433 or len(witnesses) != 2:
        raise ValueError("development population or source-question witnesses changed")
    report = dict(revision=revision, partition="development", generations=total, decisions=decisions,
                  native_sha256=digest(_native.__file__), counts=counts,
                  distinct_questions={k: len(v) for k, v in questions.items()},
                  selected_witnesses=witnesses, locators_sha256=locators.hexdigest())
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
