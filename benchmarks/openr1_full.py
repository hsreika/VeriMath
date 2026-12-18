"""Grade every generation in the pinned OpenR1 all/train split and separate held-out questions."""
import argparse
from collections import Counter, defaultdict
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from time import perf_counter
import unicodedata

import pyarrow.parquet as pq
from verimath import Verifier
from verimath.openr1 import _choices


def question_id(problem):
    normalized = " ".join(unicodedata.normalize("NFKC", problem).split())
    return hashlib.sha256(normalized.encode()).digest()


def source(path, columns, *, row_ids=None):
    """Project selected rows before converting any generations to Python."""
    selected = None if row_ids is None else set(row_ids)
    offset = 0
    with pq.ParquetFile(path) as table:
        for batch in table.iter_batches(columns=columns, batch_size=64):
            if selected is not None:
                keep = [i for i in range(batch.num_rows) if offset + i in selected]
                offset += batch.num_rows
                if not keep:
                    continue
                batch = batch.take(keep)
            yield from batch.to_pylist()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="directory containing the 20 all/train Parquet files")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    shards = [args.directory / Path(entry["path"]).name for entry in manifest["shards"]]
    assert len(shards) == 20
    # Shards 0, 1 and 19 were already inspected during development. Freeze
    # shard 18 for evaluation, excluding prompts appearing in any other shard.
    development = set()
    for index, (path, entry) in enumerate(zip(shards, manifest["shards"], strict=True)):
        with path.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != entry["sha256"]:
                raise ValueError(f"Incorrect source digest: {path.name}")
        if index != 18:
            development.update(question_id(row["problem"]) for row in source(path, ["problem"]))
    graders = {}
    stats = {name: defaultdict(Counter) for name in ("development", "holdout")}
    holdout = set()
    by_shard = []
    columns = ["problem", "question_type", "answer", "generations", "correctness_math_verify"]
    for index, path in enumerate(shards):
        digest = hashlib.sha256()
        start = perf_counter()
        questions = generations = 0
        for row in source(path, columns):
            key = question_id(row["problem"])
            partition = "holdout" if index == 18 and key not in development else "development"
            if partition == "holdout":
                holdout.add(key)
            group = stats[partition]
            questions += 1
            group["generations_per_question"][len(row["generations"])] += 1
            choices = _choices(row["problem"], row["answer"]) if row["question_type"] == "MCQ" else None
            if choices not in graders:
                graders[choices] = Verifier(completion=True, workers=1, choices=choices)
            labels = row["correctness_math_verify"]
            for gen, actual in enumerate(row["generations"]):
                v = graders[choices].verify(row["answer"], actual)
                generations += 1
                label = labels[gen] if labels is not None and gen < len(labels) else None
                group["status"][v.status] += 1
                group["upstream_agreement"][f"{v.status}/{label}"] += 1
                if v.equivalent is None:
                    group["abstentions"][f"{v.status} | {v.side or 'both'} | {v.message}"] += 1
                record = [questions - 1, gen, v.status, v.side, v.offset, v.message, v.witness]
                digest.update(json.dumps(record, ensure_ascii=False, separators=(",", ":")).encode() + b"\n")
        by_shard.append(dict(shard=index, questions=questions, generations=generations,
                             verdict_sha256=digest.hexdigest(), seconds=round(perf_counter() - start, 3)))
        print(index, questions, generations, flush=True)
    total = sum(shard["generations"] for shard in by_shard)
    assert total == sum(sum(s["status"].values()) for s in stats.values())
    assert holdout and not development.intersection(holdout)
    report = dict(dataset=manifest["dataset"], revision=manifest["revision"], config="all", split="train",
                  verimath=version("verimath"), pyarrow=version("pyarrow"), python=platform.python_version(),
                  platform=platform.platform(), normalized_development_prompts=len(development),
                  normalized_holdout_prompts=len(holdout), holdout_sha256=hashlib.sha256(b"".join(sorted(holdout))).hexdigest(),
                  questions=sum(s["questions"] for s in by_shard), generations=total, partitions=stats, shards=by_shard)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(report["questions"], "questions,", total, "generations,", len(holdout), "held-out prompts")


if __name__ == "__main__":
    main()
