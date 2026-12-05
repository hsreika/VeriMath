"""Review changed decisions by partition using a separately supplied mathematical oracle."""
import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import subprocess

from openr1_compare import DECISIONS, HERE, digest, grade, verified_partition
from openr1_full import question_id
from verimath import _native


def development(path, classify):
    counts = Counter()
    seen = set()
    for line in path.read_bytes().splitlines():
        row = json.loads(line)
        locator = (row["shard"], row["row"], row["generation"])
        if locator in seen or row["before"] in DECISIONS or row["after"] not in DECISIONS:
            raise ValueError(f"unexpected development transition at {locator}")
        seen.add(locator)
        counts[classify(row["key"], row["actual"], row["after"])] += 1
    return counts


def heldout(directory, baseline_python, transitions, classify, baseline_report, *, with_question=False):
    baseline = json.loads(baseline_report.read_bytes())
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    paths, known = verified_partition(directory, manifest, baseline)
    path = paths[18]
    data = subprocess.check_output([baseline_python, HERE / "openr1_compare.py", "--worker", path])
    header, *lines = data.splitlines()
    assert json.loads(header) == transitions["baseline"]
    seen, previous, outcomes = set(), Counter(), Counter()
    for (row, current), line in zip(grade(path), lines, strict=True):
        prompt = question_id(row["problem"])
        if prompt in known:
            continue
        seen.add(prompt)
        for before, result, response in zip(json.loads(line), current, row["generations"], strict=True):
            previous[before] += 1
            if before in DECISIONS and before != result.status:
                raise ValueError("previous held-out decision changed")
            if before not in DECISIONS and result.status in DECISIONS:
                context = (row,) if with_question else ()
                outcomes[classify(row["answer"], response, result.status, *context)] += 1
    assert sha256(b"".join(sorted(seen))).hexdigest() == baseline["holdout_sha256"]
    assert previous == transitions["previous_statuses"]["holdout"]
    return outcomes


def review(classify, description, sources, baseline_name):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("development_review", type=Path)
    parser.add_argument("--transitions", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--directory", type=Path, help="also evaluate the frozen held-out split")
    parser.add_argument("--baseline-python", type=Path)
    args = parser.parse_args()
    if bool(args.directory) != bool(args.baseline_python):
        parser.error("--directory and --baseline-python must be supplied together")
    transitions = json.loads(args.transitions.read_bytes())
    assert transitions["candidate_native_sha256"] == digest(_native.__file__)
    outcomes = {"development": development(args.development_review, classify)}
    if args.directory:
        outcomes["holdout"] = heldout(args.directory, args.baseline_python, transitions, classify, HERE / baseline_name)
    for part, counts in outcomes.items():
        gains = 0
        for change, n in transitions["changed_statuses"][part].items():
            before, after = change.split(" -> ")
            assert before not in DECISIONS
            if after in DECISIONS:
                gains += n
        assert counts.total() == gains
    source_hashes = {name: sha256((HERE / name).read_text(encoding="utf-8").encode()).hexdigest()
               for name in (*sources, "milestone_review.py", "openr1_compare.py", "openr1_full.py", "radicals.py")}
    report = dict(outcomes=outcomes, oracle_sha256=source_hashes, versions={p: version(p) for p in ("lark", "sympy")},
                  candidate_native_sha256=transitions["candidate_native_sha256"], revision=transitions["revision"])
    args.output.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(outcomes)
    if any(counts["disagreement"] for counts in outcomes.values()):
        raise SystemExit("independent mathematical disagreement")
