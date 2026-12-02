"""Compare a packed Node module with the native Python grader on all three AQuA splits."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter

import pyarrow.parquet as pq
from verimath import Verifier

ROOT = Path(__file__).resolve().parents[1]
PINS = json.loads((ROOT / "benchmarks/choice-records-results.json").read_bytes())


def fields(v):
    return [v.status, v.equivalent, v.message, v.side, v.offset, v.witness]


def controls():
    rows = []
    for value in ["\ud800", "\udfff", "\udc00\ud800", "\ud800x\ud800", "😀", "\ufffd"]:
        answer = value + "\nFinal answer: 3"
        rows.extend([["3", answer], ["?", answer], [value, answer], ["3", value]])
    for size in [32_767, 32_768, 65_535, 65_536, 65_537]:
        for unit in ["x", "😀"]:
            text = unit * size + "\ud800"
            rows.extend([["3", text], [text, "3"]])
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("splits", type=Path, nargs=3, metavar="PARQUET", help="test, validation, train")
    parser.add_argument("--module", type=Path, default=ROOT / "dist/node")
    parser.add_argument("--trials", type=int, default=7)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    pairs, sizes = [], {}
    for (split, sha), path in zip(PINS["aqua_sha256"].items(), args.splits, strict=True):
        if hashlib.sha256(path.read_bytes()).hexdigest() != sha:
            raise ValueError(f"unexpected {split} source bytes")
        table = pq.read_table(path, columns=["correct", "rationale"])
        sizes[split] = table.num_rows
        pairs.extend(zip(table["correct"].to_pylist(), table["rationale"].to_pylist(), strict=True))
    grade = Verifier(choices="ABCDE", extraction="completion", workers=1).verify
    check_math = Verifier(extraction="completion", workers=1).verify
    cases = controls()
    statuses, digest = Counter(), hashlib.sha256()
    for expected, actual in pairs:
        verdict = grade(expected, actual)
        statuses[verdict.status] += 1
        line = json.dumps(fields(verdict), ensure_ascii=False, separators=(",", ":"))
        digest.update((line + "\n").encode())
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "inputs.json"
        path.write_text(json.dumps(dict(pairs=pairs, controls=cases)), encoding="ascii")
        raw = subprocess.check_output(["node", str(ROOT / "benchmarks/node_rubrics.mjs"),
                                       str(args.module.resolve()), str(path), str(args.trials)])
    node = json.loads(raw)
    assert node["digest"] == digest.hexdigest() and node["statuses"] == statuses
    assert node["controls"] == [fields(check_math(a, b)) for a, b in cases]
    seconds = []
    for _ in range(args.trials):
        start = perf_counter()
        matches = sum(grade(key, actual).equivalent is True for key, actual in pairs)
        seconds.append(perf_counter() - start)
        assert matches == statuses["equivalent"]
    report = dict(dataset_revision=PINS["aqua_revision"], source_sha256=PINS["aqua_sha256"],
                  rows=sizes, statuses=dict(statuses), verdict_sha256=digest.hexdigest(),
                  unicode_controls=len(cases), system=platform.platform(), cpu=platform.processor(),
                  python=platform.python_version(), python_package=version("verimath"),
                  node=subprocess.check_output(["node", "--version"], text=True).strip(),
                  node_package=json.loads((args.module / "package.json").read_bytes())["version"],
                  seconds={"node": node["seconds"], "python": seconds},
                  median_seconds={"node": median(node["seconds"]), "python": median(seconds)})
    output = json.dumps(report, indent=2) + "\n"
    print(output, end="")
    if args.output:
        args.output.write_text(output, encoding="utf-8")


if __name__ == "__main__":
    main()
