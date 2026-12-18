"""Compare two installed engines row by row, checking the baseline against its recorded replay."""
import argparse
from collections import Counter, defaultdict
from hashlib import file_digest
from importlib.metadata import version
import json
from pathlib import Path
import subprocess
import sys

from openr1_full import question_id, source
from verimath import Verifier, _native
from verimath.openr1 import _choices

HERE = Path(__file__).resolve().parent
DECISIONS = {"equivalent", "not_equivalent"}


def digest(path):
    with Path(path).open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


def grade(path, row_ids):
    graders = {}
    for row in source(path, ["problem", "answer", "question_type", "generations"], row_ids=row_ids):
        key = row["answer"]
        choices = _choices(row["problem"], key) if row["question_type"] == "MCQ" else None
        if choices not in graders:
            graders[choices] = Verifier(choices=choices, completion=True, workers=1)
        yield row, [graders[choices].verify(key, text) for text in row["generations"]]


def worker(path):
    print(json.dumps({"version": version("verimath"), "native_sha256": digest(_native.__file__)}))
    for _, verdicts in grade(path, json.load(sys.stdin)):
        print(json.dumps([r.status for r in verdicts]))


def verified_partition(directory, manifest, baseline):
    paths = [directory / Path(e["path"]).name for e in manifest["shards"]]
    development = set()
    for i, (path, entry) in enumerate(zip(paths, manifest["shards"], strict=True)):
        if digest(path) != entry["sha256"]:
            raise ValueError(f"Invalid input digest for {path.name}")
        if i != 18:
            development.update(question_id(row["problem"]) for row in source(path, ["problem"]))
    assert len(development) == baseline["normalized_development_prompts"]
    return paths, development


def compare(args):
    baseline = json.loads(args.baseline_report.read_bytes())
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    assert baseline["revision"] == manifest["revision"]
    paths, development = verified_partition(args.directory, manifest, baseline)
    totals = defaultdict(Counter)
    transitions = defaultdict(Counter)
    with args.review.open("w", encoding="utf-8") as review:
        for i, path in enumerate(paths):
            # Each interpreter loads its own native extension. Buffer one shard of status names.
            selected = None
            if args.development_only and i == 18:
                selected = [j for j, row in enumerate(source(path, ["problem"]))
                            if question_id(row["problem"]) in development]
            output = subprocess.check_output([args.baseline_python, __file__, "--worker", path],
                                             input=json.dumps(selected), text=True)
            header, *lines = output.splitlines()
            public = json.loads(header)
            assert public["version"] == baseline["verimath"]
            ids = range(len(lines)) if selected is None else selected
            for row_id, (row, current), line in zip(ids, grade(path, selected), lines, strict=True):
                partition = "holdout" if i == 18 and question_id(row["problem"]) not in development else "development"
                for gen, (old, new) in enumerate(zip(json.loads(line), current, strict=True)):
                    totals[partition][old] += 1
                    if old == new.status:
                        continue
                    transitions[partition][f"{old} -> {new.status}"] += 1
                    if partition == "development" and (old in DECISIONS or new.status in DECISIONS):
                        review.write(json.dumps(dict(shard=i, row=row_id, generation=gen, before=old,
                                                     after=new.status, key=row["answer"], actual=row["generations"][gen])) + "\n")
    for part in (("development",) if args.development_only else ("development", "holdout")):
        assert totals[part] == baseline["partitions"][part]["status"]
    if args.development_only:
        assert "holdout" not in totals
    report = dict(revision=manifest["revision"], baseline=public, baseline_report_sha256=digest(args.baseline_report),
                  candidate_native_sha256=digest(_native.__file__),
                  development_only=args.development_only, previous_statuses=totals, changed_statuses=transitions)
    args.output.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(transitions, sort_keys=True))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--worker"]:
        worker(Path(sys.argv[2]))
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("directory", type=Path)
        parser.add_argument("--baseline-python", type=Path, required=True)
        parser.add_argument("--development-only", action="store_true",
                            help="exclude held-out prompts in both interpreters before grading")
        parser.add_argument("--baseline-report", type=Path, default=HERE / "evidence/v0.2.0/openr1-v011-replay.json")
        parser.add_argument("--review", type=Path, required=True, help="local development-only changed decisions JSONL")
        parser.add_argument("--output", type=Path, required=True)
        compare(parser.parse_args())
