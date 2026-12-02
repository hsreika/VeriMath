"""Select or replay a balanced subset of real OpenR1 final integer answers."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import re
import pyarrow.parquet as pq

from openr1 import DATASET, REVISION

HERE = Path(__file__).resolve().parent
SHARD_SHA256 = "fc09ca74674fdb9b2586b562ec494b94a80b90a899e3550492b952a213e7e7aa"
# A review of the problem and final answer found that these digit strings do
# not define a comparison between two standalone answers to the same question.
WITHHELD = {
    287: "The question asks for all three-digit numbers. The reference joins two answers.",
    517: "Two squares are requested. The reference joins both and the response boxes both.",
    834: "Two counts are requested. The reference gives one and the response boxes both.",
    1940: "The reference joins two sums. The model selects an option number.",
    2195: "The question has two subparts and two boxed results. The reference gives one integer.",
}
REFERENCE = re.compile(r"[+-]?[0-9]{1,100}")
BOX = r"\s*\\boxed\{\s*([+-]?[0-9]{1,100})\s*\}\s*"
WRAPPERS = [("$", "$"), ("$$", "$$"), (r"\(", r"\)"), (r"\[", r"\]"), ("", "")]
FINAL = [
    re.compile(r"(?:^|\n|\bis\s+|\banswer:\s*)" + re.escape(left) + BOX + re.escape(right)
               + r"\s*\.?\s*\Z", re.IGNORECASE)
    for left, right in WRAPPERS
]


def integers(expected, completion):
    """Read a standalone terminal boxed integer without calling a math verifier."""
    if not REFERENCE.fullmatch(expected.strip()):
        return None
    for pattern in FINAL:
        match = pattern.search(completion)
        if match:
            return int(expected), int(match[1])
    return None


def shard_rows(shard):
    with pq.ParquetFile(shard) as table:
        for batch in table.iter_batches(columns=["uuid", "answer", "generations"], batch_size=32):
            yield from batch.to_pylist()


def describe(index, row, gen, values):
    pair = [row["answer"], row["generations"][gen]]
    digest = hashlib.sha256(json.dumps(pair, ensure_ascii=False).encode()).hexdigest()
    return dict(index=index, uuid=row["uuid"], generation=gen, expected=values[0],
                actual=values[1], withheld=WITHHELD.get(index), sha256=digest)


def select(shard):
    rows, counts = [], Counter()
    for index, row in enumerate(shard_rows(shard)):
        for gen, completion in enumerate(row["generations"]):
            values = integers(row["answer"], completion)
            if values is None:
                continue
            same = values[0] == values[1]
            if counts[same] < 12:
                rows.append(describe(index, row, gen, values))
                if index not in WITHHELD:
                    counts[same] += 1
            break
        if counts[True] == counts[False] == 12:
            return dict(dataset=DATASET, revision=REVISION, split="all/train", rows=rows)
    raise RuntimeError(f"insufficient eligible integer answers: {counts}")


def reviewed_predictions(shard):
    """Read the 24 reviewed single-answer completions and verify their provenance."""
    with shard.open("rb") as source:
        digest = hashlib.sha256()
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    if digest.hexdigest() != SHARD_SHA256:
        raise ValueError("unexpected source shard")
    manifest = json.loads((HERE / "openr1-integers.json").read_text())
    needed = {r["index"]: r for r in manifest["rows"] if not r["withheld"]}
    reviewed = []
    for index, row in enumerate(shard_rows(shard)):
        saved = needed.pop(index, None)
        if saved is None:
            continue
        gen = saved["generation"]
        answer = row["generations"][gen]
        values = integers(row["answer"], answer)
        if values is None or describe(index, row, gen, values) != saved:
            raise ValueError(f"row {index} differs from the reviewed pair")
        reviewed.append((saved["uuid"], row["answer"], answer, values[0] == values[1]))
        if not needed:
            break
    if needed or len(reviewed) != 24 or sum(row[3] for row in reviewed) != 12:
        raise ValueError("expected 12 reviewed matches and 12 reviewed mismatches")
    return reviewed


def replay(manifest, shard):
    from verimath import Verifier
    if (manifest["dataset"], manifest["revision"], manifest["split"]) != (DATASET, REVISION, "all/train"):
        raise ValueError("unexpected manifest provenance")
    v = Verifier(completion=True)
    counts, outcomes = Counter(), []
    selected = {r["index"]: r for r in manifest["rows"]}
    for index, row in enumerate(shard_rows(shard)):
        if index not in selected:
            continue
        saved = selected.pop(index)
        gen = saved["generation"]
        prediction = row["generations"][gen]
        values = integers(row["answer"], prediction)
        if values is None or describe(index, row, gen, values) != saved:
            raise ValueError(f"row {saved['index']} no longer matches the reviewed inputs")
        result = v.verify(row["answer"], prediction)
        expected = values[0] == values[1]
        if saved["withheld"]:
            outcome = "unlabelled_abstention" if result.equivalent is None else "unlabelled_decision"
        elif result.equivalent is None:
            outcome = "abstained_match" if expected else "abstained_mismatch"
        elif result.equivalent == expected:
            outcome = "true_positive" if expected else "true_negative"
        else:
            outcome = "false_positive" if result.equivalent else "false_negative"
        counts[outcome] += 1
        outcomes.append([saved["index"], result.status, outcome])
        if not selected:
            break
    if selected or len(outcomes) != len(manifest["rows"]):
        raise ValueError("manifest contains missing or repeated rows")
    return dict(verimath=version("verimath"), counts=counts, outcomes=outcomes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--select", action="store_true", help="recreate the manifest before replay")
    parser.add_argument("shard", type=Path, help="the pinned all/train-00000-of-00020.parquet")
    args = parser.parse_args()
    digest = hashlib.sha256()
    with args.shard.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    if digest.hexdigest() != SHARD_SHA256:
        raise ValueError("input shard differs from the pinned dataset revision")
    path = HERE / "openr1-integers.json"
    if args.select:
        path.write_text(json.dumps(select(args.shard), indent=2) + "\n", encoding="utf-8")
    report = replay(json.loads(path.read_text(encoding="utf-8")), args.shard)
    (HERE / "openr1-integer-results.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(report["counts"])
