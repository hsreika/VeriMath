"""Replay the independently reviewed stratified sample against the installed wheel."""
import argparse
import hashlib
import json
import random
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from importlib.metadata import version
from pathlib import Path

from openr1 import DATASET, REVISION, fetch
from openr1_choices import choices_for
from verimath import Verifier


def fetch_case(review, *, choice_mode):
    item, = fetch(review["index"], length=1)
    row = item["row"]
    if item["row_idx"] != review["index"] or row["uuid"] != review["uuid"]:
        raise ValueError(f"Row identity changed at index {review['index']}")
    required = {"answer", "generations"}
    if choice_mode:
        required.update(("question_type", "problem"))
    if required.intersection(item["truncated_cells"]):
        raise ValueError(f"Truncated input at index {review['index']}")
    pair = [row["answer"], row["generations"][0]]
    digest = hashlib.sha256(json.dumps(pair, ensure_ascii=False).encode()).hexdigest()
    if digest != review["sha256"]:
        raise ValueError(f"Input changed at index {review['index']}")
    return pair, choices_for(row) if choice_mode else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--choices", action="store_true", help="use declared option labels for eligible MCQs")
    args = parser.parse_args()
    audit = json.loads(Path(__file__).with_name("openr1-review.json").read_text(encoding="utf-8"))
    if (audit["dataset"], audit["revision"], audit["split"]) != (DATASET, REVISION, "default/train"):
        raise ValueError("Unexpected dataset or revision")
    rows = audit["rows"]
    rng = random.Random(audit["seed"])
    total, count = audit["population"], len(rows)
    sampled = [rng.randrange(i * total // count, (i + 1) * total // count) for i in range(count)]
    if sampled != [r["index"] for r in rows]:
        raise ValueError("Reviewed rows differ from the sampling plan")

    verifier = Verifier(completion=True)
    choice_graders = {}
    counts, statuses = Counter(), Counter()
    outcomes = []
    with ThreadPoolExecutor(4) as workers:
        cases = workers.map(lambda review: fetch_case(review, choice_mode=args.choices), rows)
        for review, (pair, alphabet) in zip(rows, cases, strict=True):
            if alphabet and alphabet not in choice_graders:
                choice_graders[alphabet] = Verifier(completion=True, choices=alphabet)
            result = choice_graders.get(alphabet, verifier).verify(*pair)
            label = review["label"]
            if label is None:
                category = "unlabelled_abstention" if result.equivalent is None else "unlabelled_decision"
            elif result.equivalent is None:
                category = "abstained_match" if label else "abstained_mismatch"
            elif result.equivalent == label:
                category = "true_positive" if label else "true_negative"
            else:
                category = "false_positive" if result.equivalent else "false_negative"
            statuses[result.status] += 1
            counts[category] += 1
            outcomes.append([review["index"], result.status, category])
    report = dict(verimath=version("verimath"), counts=counts, statuses=statuses, outcomes=outcomes)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
