"""Measure final numeric answers on the explicit absolute-error questions in μ-MATH."""

import argparse
from collections import Counter
from fractions import Fraction as F
import hashlib
from importlib.metadata import version
import json
from math import ceil, factorial, floor
from pathlib import Path
import platform
import re
from statistics import median
import sys
from time import perf_counter_ns

from verimath import Verifier

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples"))
from bounded_reference import BoundedReference

PARQUET_SHA256 = "0ca3643d74355354a5da5dedc34556db1bc57706eb11fd508c8c0aed9519c665"
MODELS = ("GPT-4o", "Gemini-1.5-Pro", "Llama-3.1-70B-Instruct", "Qwen2.5-72B-Instruct")
QUESTION = re.compile(r"\baccuracy\b|\bestimate error\b", re.I)
KEY = re.compile(r"This is the final answer to the problem:\s*\$([^$]+)\$\s*")
# Final numeric submissions transcribed from the full responses, in MODELS order.
# The sum in row 62c22c75 is the final displayed expression in that response.
SUBMITTED = {
    "3c515761": ("3.0809", "3.0803", "3.0801", "3.0801"),
    "5eebe4a7": ("3.0723", "3.2088", "3.0715", "3.0717"),
    "60a8d80f": ("0.32923", "0.32112", "0.32926", "0.32929"),
    "62c22c75": ("1/2 + 1/80 - 1/5600 + 3/640000", "0.50", "0.503125", "0.50616107"),
    "6c4086cf": ("0.8416", "5/6", "0.8414709848079", "0.8333"),
    "74fc23ba": ("3.107", "3.107", "3.101", "3.108"),
    "934fefb4": ("5.0650", "5.0657", "5.0666", "5.0658"),
    "b775a64a": ("1.9133", "1.9132", "1.9219", "1.9134"),
}
SCALE = 10**12


def root_bounds(n, degree):
    """Find two adjacent grid points enclosing the positive root by integer powers."""
    target = n * SCALE**degree
    low, high = 0, n * SCALE
    while high - low > 1:
        mid = (low + high) // 2
        if mid**degree <= target:
            low = mid
        else:
            high = mid
    assert low**degree <= target < high**degree
    return F(low, SCALE), F(high, SCALE)


def series_bounds(terms):
    """Bound an alternating remainder by two consecutive partial sums."""
    partial = sum(terms[:-1])
    other = partial + terms[-1]
    return F(floor(min(partial, other) * SCALE), SCALE), F(ceil(max(partial, other) * SCALE), SCALE)


def references():
    k_values = range(14)
    # Integrate exp(-x²/3) termwise from 0 to 1/3.
    exp_terms = [F((-1)**k, 3**(3*k+1) * factorial(k) * (2*k+1)) for k in k_values]
    # Integrate (1+x³)^(1/5) from 0 to 1/2. Terms alternate from k=1.
    binomial_terms = []
    coefficient = F(1)
    for k in k_values:
        binomial_terms.append(coefficient / ((3*k+1) * 2**(3*k+1)))
        coefficient *= (F(1, 5) - k) / (k+1)
    sin_terms = [F((-1)**k, factorial(2*k+1)) for k in k_values]
    return {
        "3c515761": (root_bounds(90, 4), "0.0001"),
        "5eebe4a7": (root_bounds(29, 3), "0.0001"),
        "60a8d80f": (series_bounds(exp_terms), "0.00001"),
        "62c22c75": (series_bounds(binomial_terms), "0.01"),
        "6c4086cf": (series_bounds(sin_terms), "0.01"),
        "74fc23ba": (root_bounds(30, 3), "0.001"),
        "934fefb4": (root_bounds(130, 3), "0.0001"),
        "b775a64a": (root_bounds(7, 3), "0.0001"),
    }


def numeric_label(text, bounds, tolerance):
    # Transcriptions are fractions or signed sums of fractions. No VeriMath parser.
    parts = text.replace(" - ", " + -").split(" + ")
    value = sum(F(part) for part in parts)
    lower, upper = bounds
    if upper - tolerance <= value <= lower + tolerance:
        return True
    if value < lower - tolerance or value > upper + tolerance:
        return False
    raise ValueError("refine the independent enclosure to decide this row")


def select(path):
    import pyarrow.parquet as pq

    if hashlib.sha256(path.read_bytes()).hexdigest() != PARQUET_SHA256:
        raise ValueError("unrecognized μ-MATH file")
    rows = pq.read_table(path).to_pylist()
    references_by_id = references()
    kept = []
    for row in rows:
        if not QUESTION.search(row["problem_statement"]):
            continue
        task = row["uuid"][:8]
        bounds, tol = references_by_id[task]
        typed = SUBMITTED[task][MODELS.index(row["model"])]
        expected = KEY.fullmatch(row["golden_answer"]).group(1)
        kept.append(dict(uuid=row["uuid"], model=row["model"], expected=expected, abs_tol=tol,
                         bounds=[str(q) for q in bounds], actual=row["model_output"], submitted=typed,
                         published=row["label"], numeric=numeric_label(typed, bounds, F(tol))))
    assert len(rows) == 1084 and len({r["uuid"] for r in rows}) == 271
    assert len(kept) == 32
    assert {(r["uuid"][:8], r["model"]) for r in kept} == {(key, m) for key in SUBMITTED for m in MODELS}
    return kept


def confusion(labels, decisions):
    counts = Counter()
    for label, grade in zip(labels, decisions, strict=True):
        if grade is None:
            counts["abstain_correct" if label else "abstain_wrong"] += 1
        elif grade:
            counts["correct_credit" if label else "incorrect_credit"] += 1
        else:
            counts["incorrect_penalty" if label else "correct_rejection"] += 1
    return dict(counts)


def measure(rows, policy, field):
    graders = {}
    calls = []
    for row in rows:
        key = row["uuid"]
        if key not in graders:
            if policy == "enclosure":
                lo, hi = map(F, row["bounds"])
                graders[key] = BoundedReference(lo, hi, abs_tol=row["abs_tol"], completion=field).grade
            else:
                verifier = Verifier(completion=field, abs_tol=row["abs_tol"] if policy == "published_tolerance" else None)
                graders[key] = verifier.prepare(row["expected"]).verify
        calls.append((graders[key], row["actual" if field else "submitted"]))

    if policy == "enclosure":
        def sweep():
            return [grade(text) for grade, text in calls]
    else:
        def sweep():
            return [grade(text).equivalent for grade, text in calls]

    return timed(rows, sweep)


def timed(rows, sweep):
    observed = sweep()
    samples = []
    for _ in range(51):
        start = perf_counter_ns()
        current = sweep()
        samples.append(perf_counter_ns() - start)
        assert current == observed
    return {"decisions": observed, "numeric": confusion([r["numeric"] for r in rows], observed),
            "published": confusion([r["published"] for r in rows], observed),
            "median_ms": median(samples)/1e6, "p95_ms": sorted(samples)[48]/1e6, "samples_ns": samples}


def compare_math_verify(rows):
    """Compare the upstream grader and its extraction under the same numeric policy."""
    import logging
    from math_verify import parse, verify
    import sympy as sp

    logging.getLogger("math_verify").setLevel(logging.ERROR)

    def extract(text):
        return parse(text, fallback_mode="no_fallback", parsing_timeout=None)

    keys = {key: extract("$" + key + "$") for key in {r["expected"] for r in rows}}
    assert all(keys.values())

    def default_sweep():
        grades = []
        for row in rows:
            prediction = extract(row["actual"])
            grades.append(verify(keys[row["expected"]], prediction, timeout_seconds=None) if prediction else None)
        return grades

    bands = []
    for row in rows:
        lower, upper = map(sp.Rational, row["bounds"])
        tol = sp.Rational(row["abs_tol"])
        bands.append((lower - tol, upper - tol, lower + tol, upper + tol))

    def bounded_grade(text, band):
        values = extract(text)
        if len(values) != 1 or not isinstance(values[0], sp.Expr):
            return None
        value = values[0]
        # Use the decimal representation of extracted floats for exact comparisons.
        value = value.xreplace({f: sp.Rational(str(f)) for f in value.atoms(sp.Float)})
        if value.is_real is not True or value.is_algebraic is not True:
            return None
        outer_lo, inner_lo, inner_hi, outer_hi = band
        if (value < outer_lo) is sp.true or (value > outer_hi) is sp.true:
            return False
        if (value >= inner_lo) is sp.true and (value <= inner_hi) is sp.true:
            return True
        return None

    def bounded_sweep():
        return [bounded_grade(row["actual"], band) for row, band in zip(rows, bands, strict=True)]

    upstream = timed(rows, default_sweep)
    bounded = timed(rows, bounded_sweep)
    bounded["extracted_expressions"] = [[str(value) for value in extract(row["actual"])] for row in rows]
    return {"upstream_verify": upstream, "enclosure": bounded}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("parquet", type=Path)
    parser.add_argument("--math-verify", action="store_true", help="also run the Math-Verify comparison")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = select(args.parquet)
    results = {}
    for field in (True, False):
        group = "full_response" if field else "transcription"
        results[group] = {}
        for policy in ("exact", "published_tolerance", "enclosure"):
            run = measure(rows, policy, field)
            results[group][policy] = run
            print(group, policy, run["numeric"], f'{run["median_ms"]:.3f} ms / 32', flush=True)
    assert results["transcription"]["enclosure"]["decisions"] == [r["numeric"] for r in rows]
    manifest = [{**{k: v for k, v in r.items() if k != "actual"},
                 "actual_sha256": hashlib.sha256(r["actual"].encode()).hexdigest()} for r in rows]
    report = dict(parquet_sha256=PARQUET_SHA256, python=platform.python_version(), os=platform.platform(),
                  cpu=platform.processor(), verimath=version("verimath"), pyarrow=version("pyarrow"),
                  rows=manifest, results=results)
    if args.math_verify:
        report["math_verify"] = compare_math_verify(rows)
        report["math_verify_version"] = version("math-verify")
        report["sympy"] = version("sympy")
        for policy, run in report["math_verify"].items():
            print("math_verify", policy, run["numeric"], f'{run["median_ms"]:.3f} ms / 32', flush=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
