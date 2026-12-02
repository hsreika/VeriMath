"""Compare ordered rewards from mixed TRL dataset columns with CLI and scalar grading."""

import argparse
import hashlib
import json
import platform
import statistics
import subprocess
import sys
from collections import Counter
from fractions import Fraction
from importlib.metadata import version
from pathlib import Path
from random import Random
from time import perf_counter_ns

import pyarrow.parquet as pq
from absolute_tolerance import rational, submission
from answer_types import field_inputs
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS, choices_for, terminal_label
from units import select
from verimath import Verifier
from verimath.trl import make_reward_from_columns


def records(shards):
    field = field_inputs(shards)
    for row in select(shards)[0]:
        field.append(
            {
                "id": f"unit/{row['shard']}/{row['index']}/{row['generation']}",
                "expected": row["reference"],
                "actual": row["text"],
                "unit": row["unit"],
                "label": row["key"] == row["value"],
            }
        )
    for i, path in enumerate(shards):
        chosen = 0
        index = -1
        with pq.ParquetFile(path) as table:
            for batch in table.iter_batches(
                columns=["uuid", "question_type", "problem", "answer", "generations"], batch_size=64
            ):
                for row in batch.to_pylist():
                    index += 1
                    actual, expected = row["generations"][0], row["answer"]
                    if i == 0 and index == 9743:
                        assert (
                            row["uuid"] == "7abe1771-844b-5ee4-ad87-119d7f875109"
                            and "0.01" in row["problem"]
                        )
                        delta = abs(rational(expected) - submission(actual))
                        assert delta == Fraction(11, 2500)
                        field.append(
                            {
                                "id": "tolerance/0/9743/0",
                                "expected": expected,
                                "actual": actual,
                                "abs_tol": "0.01",
                                "label": delta <= Fraction("0.01"),
                            }
                        )
                    if (
                        chosen < 32
                        and (labels := choices_for(row))
                        and (val := terminal_label(actual, labels))
                    ):
                        field.append(
                            {
                                "id": f"choices/{i}/{index}/0",
                                "expected": expected,
                                "actual": actual,
                                "choices": labels,
                                "label": val == expected.strip(),
                            }
                        )
                        chosen += 1
                if chosen == 32 and (i == 1 or index >= 9743):
                    break
        assert chosen == 32
    assert len(field) == 169
    Random(317).shuffle(field)
    return field


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    field = records(args.shards)
    names = ("answer_type", "unit", "choices", "abs_tol")
    columns = {k: [r.get(k) for r in field] for k in names}
    keys = [r["expected"] for r in field]
    answers = [r["actual"] for r in field]
    payload = b"".join(
        json.dumps({k: v for k, v in r.items() if k != "label"}, ensure_ascii=False).encode() + b"\n"
        for r in field
    )
    cli = subprocess.run(
        [sys.executable, "-Im", "verimath", "batch", "--completion"],
        input=payload,
        capture_output=True,
        check=True,
    )
    parsed = [json.loads(line) for line in cli.stdout.splitlines()]
    assert [r["id"] for r in parsed] == [r["id"] for r in field]
    ref = [{"equivalent": 1.0, "not_equivalent": 0.0}.get(r["result"]["status"]) for r in parsed]
    for row, score in zip(field, ref, strict=True):
        assert score is None or score == float(row["label"]), row["id"]

    mixed = make_reward_from_columns()
    parallel = make_reward_from_columns(workers=4)
    # Both paths reuse their verifiers. The scalar baseline also gets its
    # per-row verifier assignments ahead of time, outside the timer.
    graders = {}
    plan = []
    for r in field:
        policy = tuple((name, r[name]) for name in names if name in r)
        if policy not in graders:
            graders[policy] = Verifier(completion=True, **dict(policy))
        plan.append((graders[policy], r["expected"], r["actual"]))

    def scalar():
        scores = []
        for grader, key, actual in plan:
            val = grader.verify(key, actual).equivalent
            scores.append(float(val) if val is not None else None)
        return scores

    def callback():
        return mixed(answers, keys, **columns)

    def parallel_callback():
        return parallel(answers, keys, **columns)

    timers = {"scalar": [], "from_columns": [], "from_columns_workers4": []}
    for run in range(22):
        methods = [
            ("scalar", scalar),
            ("from_columns", callback),
            ("from_columns_workers4", parallel_callback),
        ]
        for name, fn in methods[run % 3 :] + methods[: run % 3]:
            start = perf_counter_ns()
            out = fn()
            elapsed = perf_counter_ns() - start
            assert out == ref, name
            if run:
                timers[name].append(elapsed)
    stats = {
        k: {"samples_ns": v, "median_ms": statistics.median(v) / 1e6, "p95_ms": sorted(v)[19] / 1e6}
        for k, v in timers.items()
    }
    counts = Counter("ungraded" if v is None else ("match" if v else "different") for v in ref)
    assert counts["match"] + counts["different"] >= 135, "unexpected loss of coverage"
    report = {
        "dataset": DATASET,
        "revision": REVISION,
        "shard_sha256": SHARDS,
        "rows": len(field),
        "policies": len(graders),
        "input_sha256": hashlib.sha256(payload).hexdigest(),
        "scores_sha256": hashlib.sha256(json.dumps(ref).encode()).hexdigest(),
        "counts": counts,
        "ids": [r["id"] for r in field],
        "timings": stats,
        "python": platform.python_version(),
        "verimath": version("verimath"),
        "pyarrow": version("pyarrow"),
        "platform": platform.platform(),
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(f"{len(field)} complete model responses, {len(graders)} policies, {dict(counts)}")
    for name, data in stats.items():
        print(f"{name}: median {data['median_ms']:.2f} ms, p95 {data['p95_ms']:.2f} ms")


if __name__ == "__main__":
    main()
