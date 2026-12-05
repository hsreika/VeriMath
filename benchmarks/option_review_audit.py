"""Independently read each changed OpenR1 ballot and challenge its individual judgments."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

from openr1_choices import terminal_label
from openr1_compare import digest
from openr1_full import question_id
from verimath import Verifier, _native
from verimath.openr1 import _choices


# Labels and their judgments must occupy an entire sentence. Keep the original
# span so a counterfactual can change one claim inside the complete generation.
CLAIM = re.compile(
    r"(?:^|(?<=[.!?])\s+|(?<=\n))[ \t]*(?:[-*] +)?"
    r"(?:(?i:therefore|thus|hence|so),\s+)?(?:(?i:option|choice|statement|proposition) +)?"
    r"(?P<label>[A-Z]) +(?i:is) +(?P<verdict>(?i:correct|incorrect|true|false))"
    r"(?:\.(?=\s|$)|(?=[ \t]*$))", re.MULTILINE,
)


def audit(record):
    text, key = record["actual"], record["key"]
    if sha256(text.encode()).hexdigest() != record["text_sha256"] or question_id(record["problem"]).hex() != record["question_sha256"]:
        raise ValueError("review text does not match its locator")
    alphabet = _choices(record["problem"], key)
    if not alphabet:
        raise ValueError("changed response has no declared choice alphabet")
    selected = terminal_label(text, alphabet)
    if selected != record["submitted"] or (key == selected) != (record["status"] == "equivalent"):
        raise ValueError("reference and submitted label disagree with recorded comparison")
    offset = text.index("</think>") + len("</think>") if text.lstrip().startswith("<think>") else 0
    prior = text[offset:text.rindex(r"\boxed{")]
    claims = list(CLAIM.finditer(prior))
    if sorted(m["label"] for m in claims) != sorted(alphabet):
        raise ValueError("expected one separate judgment for each available choice")
    final = prior.rstrip().splitlines()[-1].lower()
    negative_request = re.search(r"\bthe (?:incorrect|false) \w+ is\b", final) is not None
    requested = ("false", "incorrect") if negative_request else ("true", "correct")
    unique = [m["label"] for m in claims if m["verdict"].lower() in requested]
    if unique != [selected]:
        raise ValueError("the marked selection disagrees with the complete ballot")
    grade = Verifier(completion=True, choices=alphabet)
    if grade.verify(key, text).status != record["status"]:
        raise ValueError("installed grader disagrees with the replay")
    for m in claims:
        start, end = m.span("verdict")
        opposite = "incorrect" if m["verdict"].lower() in ("true", "correct") else "correct"
        changed = text[:offset + start] + opposite + text[offset + end:]
        omitted = text[:offset + m.start("label")] + text[offset + m.end():]
        if grade.verify(key, changed).equivalent is not None or grade.verify(key, omitted).equivalent is not None:
            raise ValueError("an incomplete or contradictory ballot received credit or rejection")
    return len(claims)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("review", type=Path, help="local changed responses saved by choice_conclusions.py")
    p.add_argument("development", type=Path)
    p.add_argument("--output", required=True, type=Path)
    args = p.parse_args()
    replay = json.loads(args.development.read_bytes())
    native = digest(_native.__file__)
    if replay["partition"] != "development" or replay["generations"] != 440433 or native != replay["candidate_native_sha256"]:
        raise ValueError("expected the replayed development build and partition")
    checked, questions, locators = Counter(), set(), []
    with args.review.open(encoding="utf-8") as stream:
        for line in stream:
            entry = json.loads(line)
            checked["changed_generations"] += 1
            count = audit(entry)
            checked["judgments_checked"] += count
            checked["polarity_mutations"] += count
            checked["omitted_judgments"] += count
            questions.add(entry["question_sha256"])
            locators.append({k: v for k, v in entry.items() if k not in ("actual", "problem")})
    fingerprint = sha256(json.dumps(locators, sort_keys=True).encode()).hexdigest()
    if fingerprint != replay["changes_sha256"] or checked["changed_generations"] != replay["independent_checks"]:
        raise ValueError("changed records do not reproduce the replay fingerprint")
    report = dict(revision=replay["revision"], native_sha256=native, partition="development",
                  distinct_prompts=len(questions), checks=checked, changes_sha256=fingerprint)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
