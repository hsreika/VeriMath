"""Replay the 26 naturally different rational submissions from the pinned OpenR1 audit."""

import argparse
import json
import platform
import sys
from collections import Counter
from fractions import Fraction as F
from hashlib import sha256
from importlib.metadata import version
from itertools import permutations, product
from math import comb, factorial, prod
from pathlib import Path
from statistics import median
from time import perf_counter_ns

from absolute_tolerance import selected
from verimath import Verifier

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "examples"))
from bounded_reference import BoundedReference


def minimax_game():
    # Best response at each integer, then best integer partition for B.
    cost = [sum(min(2 * i, n - i) for i in range(n + 1)) for n in range(37)]
    best = {0: 0}
    favorable = 0
    for segments in range(1, 37):
        best = {
            n: min(score + cost[n - used] for used, score in best.items() if used < n)
            for n in range(segments, 37)
        }
        if segments >= 2:
            favorable += min(best[36], 216)
    return F(favorable, 35 * 216)


def carp_probability():
    def words(a, b, c):
        return factorial(57) // (
            factorial(20 - a) * factorial(20 - b) * factorial(20 - c)
        )

    total = sum(words(a, b, 3 - a - b) for a in range(4) for b in range(4 - a))
    return F(words(1, 1, 1), total)


def incenter_volume_squared():
    # A,B,C,S vertex order. Each incenter's weights are its opposite side lengths.
    weights = [[0, 5, 7, 8], [5, 0, 8, 7], [7, 8, 0, 5], [8, 7, 5, 0]]
    det = 0
    for order in permutations(range(4)):
        inversions = sum(order[i] > order[j] for i in range(4) for j in range(i + 1, 4))
        det += (-1) ** inversions * prod(weights[i][j] for i, j in enumerate(order))
    # Centered vertices have squared coordinates 11, 5 and 5/4.
    return F(det, 20**4) ** 2 * F(8, 3) ** 2 * 11 * 5 * F(5, 4)


def calculations():
    # A component separating A from B can have one, two or three vertices.
    disconnected = F(1, 8) + 2 * F(1, 2) * F(1, 16) + F(1, 2) * F(1, 8)
    arithmetic = (F("3.4") - F("1.275")) * F(16, 17) / (
        F(5, 18) * (1 + F(7, 85) + 6 + F(2, 17))
    ) + F(1, 2) * (2 + F("12.5") / (F("5.75") + F(1, 2)))
    prize = F(sum(a * b % 4 == 0 for a, b in permutations(range(1, 7), 2)), 30)
    carp = carp_probability()
    volume2 = incenter_volume_squared()
    assert F(".655") ** 2 < volume2 < F(".665") ** 2

    def cubic(x):
        return x**3 - 12 * x - 8

    assert cubic(-4) < 0 < cubic(-1) and cubic(0) < 0 < cubic(4)
    assert cubic(F("-.694595")) > 0 > cubic(F("-.694585"))
    # Each adjacent difference at index j contributes at most (1-j/2001)
    # times its magnitude. A single jump at j=1 attains the largest bound.
    averages = 2001 * max(1 - F(j, 2001) for j in range(1, 2001))
    keys = {
        "17d64d1e": averages,
        "fcf3ddd8": 1 - disconnected,
        "16055a8b": arithmetic,
        "353e9935": F(1, 2**9),
        "79bbf173": round(carp, 3),
        "d69b0ebd": 4 * prize**3 * (1 - prize),
        "c1b4060e": F("-.69459"),
        "8f501cc4": F(".66"),
        "b93e4dd0": 8 - (F("7.14") / 3 - (2 + F(2, 9)) / F("2.5")) + F(".1"),
        "4631ace0": F(100, comb(45, 6)),
    }
    half_sums = Counter(sum(digits) for digits in product(range(10), repeat=3))
    lucky = sum(n * n for n in half_sums.values())
    remaining = [
        (a, b) for a in range(11) for b in range(12) if 111 * a + 101 * b == 2019
    ]
    drained_hours = 1 / (F(1, 1) + F(1, 3))
    assert remaining == [(10, 9)] and drained_hours * 60 == 45
    assert F(3, 4) ** 4 / (1 - F(50, 200)) ** 2 == F(9, 16)
    assert (
        (34550 + 1) ** 2 < 4 * 300_000_000 < (34650 + 1) ** 2
    )  # separation in micrometres
    first_f2 = F(3 + 1, 2)  # f(0)+f(2)=3, f(2)-f(0)=1
    second_f2 = F(11 - 5, 2)  # f(2)+f(4)=11, f(4)-f(2)=5
    assert first_f2 != second_f2
    finite_series = 16 * sum(
        F((-1) ** k, (2 * k + 1) * 5 ** (2 * k + 1)) for k in range(6)
    ) - 4 * (F(1, 239) - F(1, 3 * 239**3))
    periods = [2 / (F(1, 7) + F(1, 13)), 2 / (F(1, 7) - F(1, 13))]
    extra = {
        "minimax": str(minimax_game()),
        "lucky_joint": str(F(half_sums[7] ** 2, 10**6)),
        "lucky_conditional": str(F(half_sums[7] ** 2, lucky)),
        "per_stream_seconds": list(map(str, periods)),
        "finite_series": str(finite_series),
        "carp": str(carp),
        "incenter_volume_squared": str(volume2),
        "conflicting_f2": list(map(str, [first_f2, second_f2])),
        "removed_101_cent_items": 2,
        "removed_millilitres": 50,
        "rounded_micrometres": 34600,
        "drain_hours": str(drained_hours),
        "positive_integer_d": [57 + 57 // c for c in range(2, 58) if 57 % c == 0],
    }
    return keys, extra


CONTEXT = {"dcaba999", "a33dbd36", "436891d1", "b6b58e12"}
WITHHOLD = {
    "1069d785",
    "276a5c3c",
    "d98a109a",
    "ef89af98",
    "e4f38c8b",
    "8f47417c",
    "d52940c9",
    "98547b9d",
    "537075ee",
    "48fe3757",
    "a31bc26c",
}


def exact_grader(verifier, target):
    prepared = verifier.prepare(target)

    def grade(actual):
        return prepared.verify(actual).equivalent

    return grade


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=2, type=Path)
    parser.add_argument(
        "--labels",
        type=Path,
        help="export the 15 reviewed final-answer labels for check-labels",
    )
    parser.add_argument(
        "--questions",
        type=Path,
        help="export the original questions for a blinded second review",
    )
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    pins = json.loads(
        (ROOT / "benchmarks/absolute-tolerance-results.json").read_bytes()
    )
    frozen = {r["id"]: r for r in pins["differences"]}
    rows = [r for r in selected(args.shards) if r["key"] != r["value"]]
    keys, extra = calculations()
    assert len(rows) == len(frozen) == 26 and {r["id"] for r in rows} == set(frozen)
    assert set(keys) | CONTEXT | WITHHOLD | {"7abe1771"} == {r["id"][:8] for r in rows}
    # ln(2) = 2*atanh(1/3). Bound the positive remainder by a geometric series.
    lo, hi = F(".693147"), F(".693148")
    terms = 8
    partial = 2 * sum(F(1, (2 * k + 1) * 3 ** (2 * k + 1)) for k in range(terms))
    tail = F(2, (2 * terms + 1) * 3 ** (2 * terms + 1)) * F(9, 8)
    assert lo < partial < partial + tail < hi
    integral = BoundedReference(lo, hi, abs_tol=".01", completion=True)
    exact = Verifier(completion=True)
    tolerance = Verifier(completion=True, abs_tol=".01")
    # These constructed responses copy defective keys. Keep them separate from
    # the natural generations, which were selected specifically for differences.
    by_prefix = {row["id"][:8]: row for row in rows}
    controls = []
    for line in (
        (ROOT / "examples/openr1-key-echoes.jsonl")
        .read_text(encoding="utf-8")
        .splitlines()
    ):
        control = json.loads(line)
        source = by_prefix[control["id"].split(":")[0]]
        assert (
            control["expected"] == source["expected"] and control["is_correct"] is False
        )
        result = exact.verify(control["expected"], control["actual"])
        assert result.equivalent is True
        controls.append(
            {
                "id": control["id"],
                "source_status": result.status,
                "finding": "false_accept",
            }
        )
    labels, findings, calls, baseline = [], [], [], []
    for row in rows:
        uid = row["id"]
        prefix = uid[:8]
        raw = [
            row[k] for k in ("shard", "index", "generation", "id", "expected", "actual")
        ]
        encoded = json.dumps(raw, ensure_ascii=False, separators=(",", ":")).encode()
        assert sha256(encoded).hexdigest() == frozen[uid]["sha256"]
        submission = F(row["value"])
        original = exact.verify(row["expected"], row["actual"]).equivalent
        loose = tolerance.verify(row["expected"], row["actual"]).equivalent
        reviewed = target = label = None
        if prefix in WITHHOLD:
            handling = "withhold"
        elif prefix in CONTEXT:
            handling, label = "read_response", True
        elif prefix == "7abe1771":
            handling, target = "certified_tolerance", "[0.693147,0.693148] +/- 0.01"
            assert max(abs(submission - lo), abs(submission - hi)) <= F(".01")
            label, reviewed = True, integral.grade(row["actual"])
            calls.append((integral.grade, row["actual"], label))
        else:
            key = keys[prefix]
            target = str(key)
            label = submission == key
            handling = "exact_suffices" if prefix == "4631ace0" else "question_value"
            if handling == "exact_suffices":
                assert label  # This estimate question specifies no rejection threshold.
            grade = exact_grader(exact, target)
            reviewed = grade(row["actual"])
            calls.append((grade, row["actual"], label))
        if prefix in keys or prefix == "7abe1771":
            assert reviewed is label, uid
            baseline.append(
                (exact_grader(exact, row["expected"]), row["actual"], original)
            )
        if label is not None:
            labels.append(
                {
                    "id": uid,
                    "expected": row["expected"],
                    "actual": row["actual"],
                    "extraction": "completion",
                    "is_correct": label,
                }
            )
        findings.append(
            {
                "id": uid,
                "shard": row["shard"],
                "index": row["index"],
                "generation": row["generation"],
                "key": row["key"],
                "submitted": row["value"],
                "handling": handling,
                "label": label,
                "source_exact": original,
                "source_abs_tol_001": loose,
                "reviewed_target": target,
                "reviewed_decision": reviewed,
            }
        )

    def summary(policy):
        return dict(
            Counter(
                (
                    "abstention"
                    if f[policy] is None
                    else "agreement"
                    if f[policy] is f["label"]
                    else "false_reject"
                    if f["label"]
                    else "false_accept"
                )
                for f in findings
                if f["label"] is not None
            )
        )

    def sweep(checks):
        for check, actual, expected_decision in checks:
            if check(actual) is not expected_decision:
                raise AssertionError("decision changed during benchmark")

    methods = {"source_exact": baseline, "question_rubric": calls}
    timings = {method: [] for method in methods}
    for checks in methods.values():
        sweep(checks)
    for trial in range(21):
        for name in methods if trial % 2 == 0 else reversed(methods):
            start = perf_counter_ns()
            sweep(methods[name])
            timings[name].append((perf_counter_ns() - start) / 1e6)
    medians = {name: median(samples) for name, samples in timings.items()}
    report = {
        "dataset": pins["dataset"],
        "revision": pins["revision"],
        "shard_sha256": pins["shard_sha256"],
        "python": platform.python_version(),
        "system": platform.platform(),
        "processor": platform.processor(),
        "verimath": version("verimath"),
        "counts": dict(Counter(f["handling"] for f in findings)),
        "source_exact": summary("source_exact"),
        "source_abs_tol_001": summary("source_abs_tol_001"),
        "evidence": extra,
        "rows": findings,
        "key_echo_controls": controls,
        "timed_pairs": len(calls),
        "sweep_ms": timings,
        "median_ms": medians,
    }
    print(
        f"{len(findings)} disagreements reviewed, {len(labels)} final-answer labels, {len(calls)} automated replays"
    )
    print("Exact source keys:", report["source_exact"])
    print("Source keys with a 0.01 tolerance:", report["source_abs_tol_001"])
    print(f"Constructed key echoes: {len(controls)} false accepts")
    print(
        f"Question-derived rubrics: {len(calls)} agreements, median {medians['question_rubric']:.3f} ms per warm sweep"
    )
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if args.labels:
        with args.labels.open("w", encoding="utf-8", newline="\n") as out:
            for row in labels:
                print(json.dumps(row, ensure_ascii=False), file=out)
    if args.questions:
        with args.questions.open("w", encoding="utf-8", newline="\n") as out:
            for row in rows:
                print(
                    json.dumps(
                        {"id": row["id"], "problem": row["problem"]}, ensure_ascii=False
                    ),
                    file=out,
                )


if __name__ == "__main__":
    main()
