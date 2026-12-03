"""Grade complete OpenR1 counting responses and time the extracted formulas."""
import argparse
from collections import Counter
from hashlib import file_digest
from importlib.metadata import version
from itertools import permutations
import json
from math import comb, factorial, perm
from pathlib import Path
import platform
import subprocess
import sys

import pyarrow.parquet as pq

from binomial_counts import exact, measure, submitted
from metric_area import PINS
from metric_volume import replay


def reviewed_counts():
    # One-based Parquet rows. The benchmark notes give each counting argument.
    residue_five = sum(int("".join(p)) % 7 == 5 for p in permutations("1234567"))
    return {
        (0, 3478): factorial(8) * 2**8,
        (0, 5962): factorial(7)**2 * 2**7,
        (1, 1044): factorial(10) * factorial(4) * comb(8, 4),
        (1, 3391): factorial(15)**2,
        (19, 28): residue_five,
        (19, 1505): factorial(6) * 5 * factorial(4),
        (19, 2833): factorial(3) * factorial(3)**3,
        (19, 3739): comb(9, 2) * comb(7, 3) * perm(10, 3),
    }


def cli(python, rows):
    payload = "".join(json.dumps(r) + "\n" for r in rows).encode()
    run = subprocess.run([python, "-Im", "verimath", "batch", "--completion", "--answer-type", "count"],
                         input=payload, capture_output=True, check=True, timeout=30)
    assert json.loads(run.stderr)["rows"] == len(rows)
    return [json.loads(line)["result"]["status"] for line in run.stdout.splitlines()]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=3, help="all/train Parquet shards 0, 1 and 19")
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--exports", type=Path, nargs=3, help="also check all original response verdicts")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows, cases, pairs = [], [], []
    reviewed = reviewed_counts()
    for (shard, pin), path in zip(PINS.items(), args.shards, strict=True):
        with path.open("rb") as source:
            assert file_digest(source, "sha256").hexdigest() == pin
        table = pq.read_table(path, columns=["uuid", "answer", "generations"])
        for (part, line), count in reviewed.items():
            if part != shard:
                continue
            row, = table.slice(line - 1, 1).to_pylist()
            key = row["answer"]
            assert exact(key) == count
            for i, text in enumerate(row["generations"]):
                expression = submitted(text)
                value = exact(expression)
                rows.append(dict(expected=key, actual=text))
                cases.append(dict(shard=shard, row=line, uuid=row["uuid"], generation=i,
                                  count=count, submission=expression, value=value))
                pairs.append((key, expression, count == value))

    public = cli(args.baseline_python, rows)
    candidate = cli(sys.executable, rows)
    for case, before, after in zip(cases, public, candidate, strict=True):
        assert after == ("equivalent" if case["count"] == case["value"] else "not_equivalent")
        case.update(baseline_status=before, candidate_status=after)
    # Add one off-by-one control per original response to the timing workload.
    controls = [(row["expected"], str(c["count"] + 1), False) for row, c in zip(rows, cases, strict=True)]
    timings = measure(pairs + controls)
    report = dict(python=platform.python_version(), platform=platform.platform(), cpu=platform.processor(),
                  packages={p: version(p) for p in ["verimath", "sympy", "antlr4-python3-runtime", "pyarrow"]},
                  baseline_version=subprocess.check_output([args.baseline_python, "-Ic",
                      "from importlib.metadata import version; print(version('verimath'))"], text=True).strip(),
                  parquet_sha256=PINS, cases=cases, timings=timings)
    if args.exports:
        report["original_rubric_replay"] = replay(args.exports)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Full responses: {dict(Counter(public))} before, {dict(Counter(candidate))} after")
    for name, timing in timings.items():
        print(f"{name}: {timing['median_us']:.2f} us per extracted pair")


if __name__ == "__main__":
    main()
