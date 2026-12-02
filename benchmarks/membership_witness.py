"""Check exact solution-set witnesses against independent membership evaluations."""

import argparse
import hashlib
import json
import platform
import statistics
from collections import Counter
from fractions import Fraction
from importlib.metadata import version
from pathlib import Path
from time import perf_counter_ns

import sympy as sp
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS
from openr1_integers import shard_rows
from openr1_intervals import final_set, interval_set
from verimath import Verifier

ROOT = Path(__file__).resolve().parent


def field_cases(shards):
    cases = []
    for i, path in enumerate(shards):
        with path.open("rb") as stream:
            assert hashlib.file_digest(stream, "sha256").hexdigest() == SHARDS[i]
        prior = json.loads((ROOT / f"openr1-named-intervals-shard{i}.json").read_bytes())["pairs"]
        selected = {r["index"]: r for r in prior}
        for idx, row in enumerate(shard_rows(path)):
            if idx not in selected:
                continue
            record = selected[idx]
            original, actual = row["answer"], row["generations"][0]
            raw = json.dumps([original, actual], ensure_ascii=False).encode()
            assert record["uuid"] == row["uuid"] and hashlib.sha256(raw).hexdigest() == record["sha256"]
            _, candidate = final_set(actual)
            for kind, key in (("original", original), ("one_point", record["control_reference"])):
                name, expected = interval_set(key)
                only_point = None if kind == "original" else record["distinguishing_point"]
                cases.append(
                    (f"{i}/{idx}/{kind}", name or "x", key, actual, expected, candidate, only_point)
                )
    assert len(cases) == 204
    return cases


def check_original_problems(witnesses):
    # Re-evaluate the original exercises at the two independently confirmed points.
    examples = {r["id"]: r for r in witnesses if r["id"].endswith("/original")}
    assert set(examples) == {"0/6846/original", "1/10931/original"}
    subset = examples["0/6846/original"]
    assert (subset["variable"], Fraction(subset["value"])) == ("a", 0)
    # |x-2| < 0 has no real solutions, hence A is a subset of B. B also
    # contains x=2, so the conclusion holds for a proper-subset reading.
    assert Fraction(2 * 2 - 1, 2 + 2) <= 1
    logs = examples["1/10931/original"]
    x = Fraction(logs["value"])
    assert (logs["variable"], x) == ("x", Fraction(-1, 5))
    base = Fraction(3, 2) * x * x - Fraction(4, 3) * x + Fraction(5, 6)
    arg1, arg2 = 1 + 4 * x * x, 1 - 4 * x * x
    outer_base = 1 - 16 * x**4
    assert base > 0 and base != 1 and arg2 > 0 and outer_base > 0 and outer_base != 1
    assert arg1 == base == Fraction(29, 25)
    assert arg1 * arg2 == outer_base == Fraction(609, 625)
    # The first factor reduces to log_base(outer_base). Its product with
    # log_outer_base(base) equals 1 by change of base.
    assert all(r["in_expected"] and not r["in_actual"] for r in examples.values())
    return {
        "subset_a": subset["value"],
        "logarithm_x": str(x),
        "log_base": str(base),
        "second_argument": str(arg2),
        "outer_base": str(outer_base),
        "left_hand_side": "1",
    }


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    cases = field_cases(args.shards)
    graders = {name: Verifier(variable=name, completion=True) for name in {row[1] for row in cases}}
    plan = [(graders[name].prepare(key), actual) for _, name, key, actual, *_ in cases]
    counts = {"original": Counter(), "one_point": Counter()}
    witnesses = []
    expected_scores = []
    for (case_id, name, _, _, a, b, single), (key, actual) in zip(cases, plan, strict=True):
        verdict, w = key.inspect(actual)
        label = a == b
        assert verdict.equivalent is label, case_id
        expected_scores.append(label)
        group = counts[case_id.split("/")[-1]]
        if label:
            assert w is None
            group["equal"] += 1
            continue
        assert w is not None and w.variable == name, case_id
        q = sp.Rational(w.value)
        assert (w.in_expected, w.in_actual) == (
            bool(a.contains(q)),
            bool(b.contains(q)),
        ) and w.in_expected != w.in_actual
        if single is not None:
            assert q == sp.Rational(single), case_id
        witnesses.append(
            {
                "id": case_id,
                "variable": w.variable,
                "value": w.value,
                "in_expected": w.in_expected,
                "in_actual": w.in_actual,
            }
        )
        group["different_with_verified_point"] += 1

    # Cache both references and original completion strings outside the timed sweeps.
    def verify():
        return [key.verify(candidate) for key, candidate in plan]

    def inspect():
        return [key.inspect(candidate) for key, candidate in plan]

    samples = {"verify": [], "inspect": []}
    by_id = {r["id"]: (r["variable"], r["value"], r["in_expected"], r["in_actual"]) for r in witnesses}
    expected_points = [by_id.get(row[0]) for row in cases]
    for sweep in range(52):
        methods = [("verify", verify), ("inspect", inspect)]
        for name, fn in methods if sweep % 2 == 0 else reversed(methods):
            start = perf_counter_ns()
            out = fn()
            elapsed = perf_counter_ns() - start
            if name == "inspect":
                assert [
                    (w.variable, w.value, w.in_expected, w.in_actual) if w else None for _, w in out
                ] == expected_points
                out = [r for r, _ in out]
            assert [r.equivalent for r in out] == expected_scores
            del out
            if sweep:
                samples[name].append(elapsed)
    timings = {
        name: {"samples_ns": v, "median_ms": statistics.median(v) / 1e6, "p95_ms": sorted(v)[48] / 1e6}
        for name, v in samples.items()
    }
    data = {
        "dataset": DATASET,
        "revision": REVISION,
        "shard_sha256": SHARDS,
        "rows": len(cases),
        "counts": counts,
        "witnesses": witnesses,
        "original_checks": check_original_problems(witnesses),
        "timings": timings,
        "median_paired_delta_ms": statistics.median(
            i - v for i, v in zip(samples["inspect"], samples["verify"], strict=True)
        )
        / 1e6,
        "versions": {
            "verimath": version("verimath"),
            "python": platform.python_version(),
            "sympy": version("sympy"),
            "pyarrow": version("pyarrow"),
        },
        "platform": platform.platform(),
    }
    args.output.write_text(json.dumps(data, indent=2) + "\n", encoding="utf8")
    print(json.dumps(counts))
    for name, stats in timings.items():
        print(f"{name}: median {stats['median_ms']:.3f} ms, p95 {stats['p95_ms']:.3f} ms")


if __name__ == "__main__":
    run()
