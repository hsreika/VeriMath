"""Apply the development oracle to new held-out decisions and report only aggregate results."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from fraction_root_review import review
from openr1_compare import DECISIONS, HERE, digest, grade, verified_partition
from openr1_full import question_id
from verimath import _native


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    baseline = json.loads((HERE / "openr1-v011-replay.json").read_bytes())
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    paths, development = verified_partition(args.directory, manifest, baseline)
    path = paths[18]
    data = subprocess.check_output([args.baseline_python, HERE / "openr1_compare.py", "--worker", path])
    header, *lines = data.splitlines()
    public = json.loads(header)
    assert public["version"] == baseline["verimath"]
    seen, statuses, outcomes = set(), Counter(), Counter()
    with TemporaryDirectory() as directory:
        pair = Path(directory) / "pair.jsonl"
        for index, ((row, current), line) in enumerate(zip(grade(path), lines, strict=True)):
            prompt = question_id(row["problem"])
            if prompt in development:
                continue
            seen.add(prompt)
            for gen, (old, new) in enumerate(zip(json.loads(line), current, strict=True)):
                statuses[old] += 1
                if old == new.status or new.status not in DECISIONS:
                    continue
                pair.write_text(json.dumps(dict(shard=18, row=index, generation=gen, key=row["answer"],
                                                actual=row["generations"][gen], after=new.status)) + "\n", encoding="utf-8")
                try:
                    review(pair)
                except ValueError:
                    outcomes["oracle abstention"] += 1
                except AssertionError:
                    outcomes["disagreement"] += 1
                else:
                    outcomes["agreement"] += 1
    fingerprint = sha256(b"".join(sorted(seen))).hexdigest()
    assert fingerprint == baseline["holdout_sha256"] and statuses == baseline["partitions"]["holdout"]["status"]
    # Normalize checkout line endings when identifying the two frozen oracle sources.
    sources = {name: sha256((HERE / name).read_text(encoding="utf-8").encode()).hexdigest()
               for name in ("fraction_root_review.py", "radicals.py")}
    report = dict(revision=manifest["revision"], baseline=public, candidate_native_sha256=digest(_native.__file__),
                  holdout_sha256=fingerprint, generations=statuses.total(), outcomes=outcomes, oracle_sha256=sources)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(statuses.total(), "held-out generations,", dict(outcomes))


if __name__ == "__main__":
    main()
