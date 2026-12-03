"""Check JavaScript counterexamples against independent interval membership on OpenR1."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import platform
import statistics
import subprocess

import sympy as sp
from membership_witness import check_original_problems, field_cases
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--module", type=Path, required=True, help="built or installed Node package")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    cases = field_cases(args.shards)
    rows = [dict(id=case_id, variable=variable, key=key, actual=actual)
            for case_id, variable, key, actual, *_ in cases]
    payload = json.dumps(rows, ensure_ascii=False).encode("utf-8")
    process = subprocess.run(
        ["node", Path(__file__).with_suffix(".mjs"), args.module.resolve()],
        input=payload, stdout=subprocess.PIPE, check=True,
    )
    report = json.loads(process.stdout)
    counts, witnesses = Counter(), []
    for case, result in zip(cases, report.pop("inspections"), strict=True):
        case_id, variable, _, _, expected, candidate, single = case
        same = expected == candidate
        assert result["equivalent"] is same, case_id
        assert result["status"] == ("equivalent" if same else "not_equivalent"), case_id
        counts[result["status"]] += 1
        point = result["counterexample"]
        if same:
            assert point is None, case_id
            continue
        q = sp.Rational(point["value"])
        assert point["variable"] == variable and point["in_expected"] != point["in_actual"], case_id
        memberships = (bool(expected.contains(q)), bool(candidate.contains(q)))
        assert (point["in_expected"], point["in_actual"]) == memberships, case_id
        if single is not None:
            assert q == sp.Rational(single), case_id
        witnesses.append(dict(id=case_id, **point))
    median = {name: statistics.median(v) for name, v in report["samples_ms"].items()}
    report.update(
        dataset=DATASET, revision=REVISION, shard_sha256=SHARDS,
        input_sha256=hashlib.sha256(payload).hexdigest(), rows=len(rows), counts=counts,
        checked_points=len(witnesses), natural_checks=check_original_problems(witnesses),
        median_ms=median, system=platform.platform(), cpu=platform.processor(), sympy=sp.__version__,
        package=json.loads((args.module / "package.json").read_bytes())["version"],
        wasm_sha256=hashlib.sha256((args.module / "verimath_bg.wasm").read_bytes()).hexdigest(),
    )
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"{len(rows)} grades, {len(witnesses)} independently checked points. Median milliseconds: {median}")


if __name__ == "__main__":
    main()
