"""Replay the independently reviewed stratified sample against the installed wheel."""
import hashlib
import json
import random
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from importlib.metadata import version
from pathlib import Path

from openr1 import DATASET, REVISION, fetch
from verimath import Verifier


def fetch_pair(review):
    item, = fetch(review["index"], length=1)
    row = item["row"]
    if item["row_idx"] != review["index"] or row["uuid"] != review["uuid"]:
        raise ValueError(f"Row identity changed at index {review['index']}")
    if {"answer", "generations"}.intersection(item["truncated_cells"]):
        raise ValueError(f"Truncated input at index {review['index']}")
    pair = [row["answer"], row["generations"][0]]
    digest = hashlib.sha256(json.dumps(pair, ensure_ascii=False).encode()).hexdigest()
    if digest != review["sha256"]:
        raise ValueError(f"Input changed at index {review['index']}")
    return pair


def main():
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
    counts, statuses = Counter(), Counter()
    outcomes = []
    with ThreadPoolExecutor(4) as workers:
        for review, pair in zip(rows, workers.map(fetch_pair, rows), strict=True):
            result = verifier.verify(*pair)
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
