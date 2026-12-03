"""Sample unrecognized OpenR1 keys blindly and test a proposed variable-inference policy."""
import argparse
from collections import Counter
from functools import lru_cache
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import string

from openr1_full import question_id, source
from verimath import VerificationError, Verifier
from verimath._references import OPERATIONAL
from verimath.openr1 import _choices


SALT = b"verimath-key-audit-v1"
UNKNOWN = "unknown variable, function or command"
CONTROLS = Path(__file__).resolve().parents[1] / "examples" / "openr1-reference-controls.jsonl"
# These three unit declarations come from reading the question. The report derives
# the answers independently and explains the scale of an unlabelled magnitude.
UNIT_CASES = {
    (5, 5092): ("km²", "11000000 m²", "11 m²"),
    (16, 6465): ("cm²", "5400 mm²", "55 cm²"),
    (19, 3031): ("percent", "10%", "0.1"),
}


def development_shards(directory):
    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    shards = {}
    for index, item in enumerate(manifest["shards"]):
        if index == 18:
            continue
        path = directory / Path(item["path"]).name
        with path.open("rb") as file:
            if hashlib.file_digest(file, "sha256").hexdigest() != item["sha256"]:
                raise ValueError(f"Incorrect source digest for {path.name}")
        shards[index] = path
    return manifest, shards


def select(shards, default):
    @lru_cache(maxsize=8192)
    def unknown_key(key):
        result = default.verify(key, "0")
        return (result.status, result.side, result.message) == ("unsupported_expression", "expected", UNKNOWN)

    rows = {}
    unique = {}
    for index, path in shards.items():
        rows[index] = {}
        for number, row in enumerate(source(path, ["problem", "answer", "question_type"])):
            problem, key = row["problem"], row["answer"]
            if row["question_type"] == "MCQ" and _choices(problem, key) is not None:
                continue
            if unknown_key(key):
                rows[index][number] = key
                unique.setdefault(question_id(problem), (index, number))
    sample = sorted(unique, key=lambda digest: hashlib.sha256(SALT + digest).digest())[:64]
    return rows, len(unique), [unique[digest] for digest in sample]


def review_sheet(shards, sample):
    cases = {}
    for index, path in shards.items():
        selected = {row for shard, row in sample if shard == index}
        for number, row in enumerate(source(path, ["problem", "answer"])):
            if number in selected:
                cases[index, number] = dict(shard=index, row=number, **row)
    return [cases[location] for location in sample]


def evaluate(shards, rows, sample, default):
    graders = {c: Verifier(completion=True, workers=1, variable=c) for c in string.ascii_lowercase if c != "x"}

    @lru_cache(maxsize=8192)
    def declaration(key):
        # A one-letter indeterminate must occur literally in a parseable reference.
        possible = []
        for c, grader in graders.items():
            if c in key:
                try:
                    grader.prepare(key)
                except VerificationError as error:
                    if error.result.status == "resource_limit_exceeded":
                        return None
                    if error.result.status in OPERATIONAL:
                        raise
                    continue
                possible.append(c)
        return possible[0] if len(possible) == 1 else None

    outcomes = Counter()
    variable_rows = 0
    generation_count = 0
    reviewed_units = []
    for index, path in shards.items():
        for number, row in enumerate(source(path, ["generations"])):
            if number not in rows[index]:
                continue
            key = rows[index][number]
            generation_count += len(row["generations"])
            if (index, number) in UNIT_CASES:
                unit, good, bad = UNIT_CASES[index, number]
                unit_grader = Verifier(completion=True, workers=1, unit=unit)
                reviewed_units.append(dict(
                    shard=index, row=number, unit=unit,
                    responses=[dict(default=default.verify(key, text).status,
                                    reviewed=unit_grader.verify(key, text).status) for text in row["generations"]],
                    controls=[dict(answer=text, correct=correct,
                                   status=unit_grader.verify(key, f"Final answer: {text}").status)
                              for text, correct in [(good, True), (bad, False)]]))
            variable = declaration(key)
            if variable is None:
                continue
            variable_rows += 1
            for actual in row["generations"]:
                original = default.verify(key, actual)
                inferred = graders[variable].verify(key, actual)
                outcomes[(original.status, inferred.status)] += 1

    controls = []
    for line in CONTROLS.read_text(encoding="utf-8").splitlines():
        case = json.loads(line)
        shard, number = case["shard"], case["row"]
        if (shard, number) not in sample:
            raise ValueError("Control outside the predetermined sample")
        key = rows[shard][number]
        variable = declaration(key)
        if case["expected"] != key or case.get("variable") != variable:
            raise ValueError(f"Control key or variable differs at {shard}/{number}")
        submission = case["actual"]
        original = default.verify(key, submission)
        inferred = graders.get(variable, default).verify(key, submission)
        controls.append(dict(id=case["id"], default=original.status, inferred=inferred.status))

    return dict(selected_generations=generation_count, uniquely_parseable_rows=variable_rows,
                transitions=[dict(before=a, after=b, generations=n) for (a, b), n in sorted(outcomes.items())],
                sample=[dict(shard=i, row=j, variable=declaration(rows[i][j])) for i, j in sample],
                controls=controls, reviewed_units=reviewed_units)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--review-sheet", type=Path, help="write questions and keys only for blind review")
    mode.add_argument("--output", type=Path, help="write aggregate results and labelled controls")
    args = parser.parse_args()
    manifest, shards = development_shards(args.directory)
    default = Verifier(completion=True, workers=1)
    rows, unique, sample = select(shards, default)
    if args.review_sheet:
        report = review_sheet(shards, sample)
    else:
        report = dict(dataset=manifest["dataset"], revision=manifest["revision"], verimath=version("verimath"),
                      shards=list(shards), selected_question_rows=sum(map(len, rows.values())),
                      unique_prompts=unique, sampling_salt=SALT.decode(),
                      **evaluate(shards, rows, sample, default))
    (args.review_sheet or args.output).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
