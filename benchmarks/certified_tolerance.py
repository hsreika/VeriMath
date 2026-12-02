"""Check rounded-key grades against an independent Arb ball-arithmetic implementation."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
import statistics
import subprocess
from time import perf_counter_ns

from flint import arb, ctx
import pyarrow.parquet as pq
import sympy as sp

from openr1 import DATASET, REVISION
from openr1_choices import SHARDS
from radicals import exact_latex, final_box
from verimath import Verifier


def ball(expression):
    if expression == sp.pi:
        return arb.pi()
    if expression.is_Rational:
        return arb(int(expression.p)) / int(expression.q)
    if expression.is_Add:
        return sum(map(ball, expression.args), arb(0))
    if expression.is_Mul:
        result = arb(1)
        for factor in expression.args:
            result *= ball(factor)
        return result
    if expression.is_Pow:
        base, exponent = expression.args
        if exponent.is_Integer:
            return ball(base)**int(exponent)
        if exponent.is_Rational and exponent.q == 2:
            return ball(base).sqrt()**int(exponent.p)
    raise ValueError(f"unsupported oracle expression {expression}")


def judge(value, key, tolerance):
    distance = abs(value - arb(key))
    bound = arb(tolerance)
    if distance <= bound:
        return True
    if distance > bound:
        return False
    raise ValueError("independent ball overlaps the tolerance boundary")


def decimal_text(integer, places):
    digits = str(abs(integer)).rjust(places + 1, "0")
    return ("-" if integer < 0 else "") + digits[:-places] + "." + digits[-places:]


def baseline_batch(python, records):
    data = b"".join((json.dumps(row) + "\n").encode() for row in records)
    run = subprocess.run([python, "-Im", "verimath", "batch", "--completion"],
                         input=data, capture_output=True, timeout=120)
    grades = [json.loads(line) for line in run.stdout.splitlines()]
    assert run.returncode in (0, 2) and json.loads(run.stderr)["rows"] == len(records)
    assert [v["id"] for v in grades] == [r["id"] for r in records]
    return [v["result"]["status"] for v in grades]


def field(path, index, baseline):
    with path.open("rb") as source:
        assert hashlib.file_digest(source, "sha256").hexdigest() == SHARDS[index]
    counts, results, records = Counter(), [], []
    with pq.ParquetFile(path) as table:
        for batch in table.iter_batches(columns=["uuid", "answer", "generations"], batch_size=64):
            for row in batch.to_pylist():
                counts["total"] += 1
                key = row["answer"].strip()
                if not re.fullmatch(r"[+-]?[0-9]{0,12}\.[0-9]{1,12}", key):
                    continue
                counts["decimal_keys"] += 1
                submission = row["generations"][0]
                final = final_box(submission)
                if not final or not any(t in final for t in (r"\sqrt", r"\pi", "π")):
                    continue
                counts["single_box_with_pi_or_root"] += 1
                expression = exact_latex(final, allow_pi=True)
                if expression is None:
                    continue
                places = len(key.split(".")[1])
                tolerance = decimal_text(5, places + 1)
                equivalent = judge(ball(expression), key, tolerance)
                result = Verifier(abs_tol=tolerance, completion=True).verify(key, submission)
                if result.equivalent is not None:
                    assert result.equivalent is equivalent, row["uuid"]
                records.append(dict(id=row["uuid"], expected=key, actual=submission, abs_tol=tolerance))
                results.append(dict(id=row["uuid"], key=key, submission=str(expression), tolerance=tolerance,
                                    oracle=equivalent, status=result.status))
    for result, old in zip(results, baseline_batch(baseline, records), strict=True):
        result["baseline"] = old
    return dict(selection=dict(counts), outcomes=results)


def controls():
    cases = []
    for i in range(96):
        a, d, k, q = (i % 17) - 8, (2, 3, 5, 7, 11)[i % 5], (-3, -1, 1, 2, 5)[(i // 5) % 5], i % 7 + 1
        power = f"pi^{k}" if k > 0 else f"(1/pi^{abs(k)})"
        text = f"({a}*sqrt({d})+{power})/{q}"
        places = (3, 9, 24, 60)[i % 4]
        value = (a * arb(d).sqrt() + arb.pi()**k) / q
        floor = int((value * 10**places).floor().unique_fmpz())
        tolerance = decimal_text(1, places)
        for delta in (0, 2):
            key = decimal_text(floor + delta, places)
            want = judge(value, key, tolerance)
            assert want is (delta == 0)
            cases.append((key, tolerance, text, (a, d, k, q), want))
    graders = {tol: Verifier(abs_tol=tol, cache_size=0) for _, tol, *_ in cases}

    def verimath_case(key, tol, text, params):
        return graders[tol].verify(key, text).equivalent

    def arb_case(key, tol, text, params):
        a, d, k, q = params
        return judge((a * arb(d).sqrt() + arb.pi()**k) / q, key, tol)

    times = {}
    for name, method in (("verimath", verimath_case), ("arb_typed", arb_case)):
        samples = []
        for i in range(24):
            start = perf_counter_ns()
            actual = [method(key, tol, text, params) for key, tol, text, params, _ in cases]
            elapsed = perf_counter_ns() - start
            assert actual == [c[-1] for c in cases]
            if i >= 4:
                samples.append(elapsed / len(cases) / 1000)
        times[name] = dict(median_us=statistics.median(samples), p95_us=sorted(samples)[18])
    return dict(accepted=sum(c[-1] for c in cases), rejected=sum(not c[-1] for c in cases), timing=times)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=2, type=Path)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    ctx.prec = 640
    reports = [field(path, i, args.baseline_python.absolute()) for i, path in enumerate(args.shards)]
    result = dict(dataset=DATASET, revision=REVISION, shards=SHARDS, field=reports,
                  controls=controls(), python=platform.python_version(), system=platform.platform(),
                  verimath=version("verimath"), python_flint=version("python-flint"), oracle_bits=ctx.prec)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    for report in reports:
        print(report["selection"], dict(Counter(row["status"] for row in report["outcomes"])))
    print("Boundary controls:", result["controls"])


if __name__ == "__main__":
    main()
