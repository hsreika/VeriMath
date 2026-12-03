"""Replay three pinned OpenR1 exports and check new decisions against the questions."""
import argparse
from collections import Counter
from importlib.metadata import version
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from verimath import Verifier
from openr1_import import digest, grade


# Closed endpoints were derived from the questions. For the negative controls
# we remove exactly one included point from each solution set.
SOLUTIONS = {
    0: {2098: "[-1/3,inf)", 2481: "[-1,4)", 4907: "[3/2,inf)",
        10146: "[-2,inf)", 10339: "[2,inf)"},
    1: {357: "[-1,inf)", 1288: "[3/8,inf)", 2843: "(-inf,-6]", 7395: "[2023,inf)"},
    19: {1920: "[-1,inf)", 4712: "[2,8)", 5962: "[-3,inf)", 6212: "[2,inf)"},
}


def replay(inputs, baseline):
    root = Path(__file__).resolve().parent
    pins = json.loads((root / "openr1-generations-results.json").read_bytes())["shards"]
    before = json.loads((root / "signed-powers-results.json").read_bytes())["openr1"]
    verifier = Verifier(completion=True)
    report = {}
    with TemporaryDirectory() as directory:
        old, new = [Path(directory) / name for name in ("old.jsonl", "new.jsonl")]
        for shard, source in zip(SOLUTIONS, inputs, strict=True):
            pin = pins[str(shard)]
            assert digest(source) == pin["export_sha256"]
            for python, path in ((baseline, old), (sys.executable, new)):
                assert grade([python, "-Im", "verimath", "batch"], source, path)["rows"] == pin["responses"]
            assert digest(old) == before[str(shard)]["verdict_sha256"]
            changes = Counter()
            reviewed = []
            with source.open("rb") as rows, old.open("rb") as previous, new.open("rb") as candidate:
                for raw, left, right in zip(rows, previous, candidate, strict=True):
                    if left == right:
                        continue
                    row = json.loads(raw)
                    a, b = [json.loads(line) for line in (left, right)]
                    assert a["id"] == row["id"] == b["id"] and a["line"] == b["line"]
                    prior, now = a["result"]["status"], b["result"]["status"]
                    changes[prior + " to " + now] += 1
                    assert prior not in ("equivalent", "not_equivalent")
                    if now not in ("equivalent", "not_equivalent"):
                        continue
                    reference = "x in " + SOLUTIONS[shard][row["source_row"]]
                    open_endpoint = reference.replace("[", "(").replace("]", ")")
                    assert now == "equivalent" and reference != open_endpoint
                    for operand in (row["expected"], row["actual"]):
                        assert verifier.verify(reference, operand).equivalent is True
                        assert verifier.verify(open_endpoint, operand).equivalent is False
                    reviewed.append([row["source_row"], row["generation"]])
            assert {r for r, _ in reviewed} == set(SOLUTIONS[shard])
            report[shard] = dict(rows=pin["responses"], identical=pin["responses"] - sum(changes.values()),
                                 changes=changes, reviewed=reviewed, verdict_sha256=digest(new))
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exports", nargs=3, type=Path, help="all-generation exports for shards 0, 1 and 19 in order")
    parser.add_argument("--baseline-python", required=True, type=Path, help="Python with the RC56 wheel")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    before = subprocess.check_output([args.baseline_python, "-Im", "verimath", "--version"], text=True).strip()
    results = replay(args.exports, args.baseline_python)
    args.output.write_text(json.dumps({"baseline": before, "candidate": version("verimath"), "shards": results},
                                      indent=2) + "\n", encoding="utf-8")
    for shard, result in results.items():
        print(f"Shard {shard}: {result['rows']} responses, {len(result['reviewed'])} new checked decisions")


if __name__ == "__main__":
    main()
