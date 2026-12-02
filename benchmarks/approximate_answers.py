"""Replay numerical declarations on the original μ-MATH responses with two installed wheels."""
import argparse
from fractions import Fraction as F
import json
from pathlib import Path
import subprocess
import sys

from mu_math import QUESTION, measure, root_bounds, select


def cli(python, records):
    stream = "\n".join(map(json.dumps, records)).encode()
    run = subprocess.run([python, "-Im", "verimath", "batch", "--completion", "--workers", "4"],
                         input=stream, capture_output=True, timeout=90)
    if run.returncode not in (0, 2):
        raise RuntimeError(run.stderr.decode(errors="replace")[-1000:])
    summary = json.loads(run.stderr)
    grades = [json.loads(line)["result"] for line in run.stdout.splitlines()]
    assert summary["invalid_records"] == 0 and len(grades) == len(records)
    assert not any(g["status"] in ("timeout", "cancelled", "internal_execution_failure") for g in grades)
    return grades


def decision(verdict):
    return {"equivalent": True, "not_equivalent": False}.get(verdict["status"])


def enclosed(python, rows):
    records = [dict(expected=bound, actual=row["actual"], abs_tol=row["abs_tol"])
               for row in rows for bound in row["bounds"]]
    results = list(map(decision, cli(python, records)))
    return [a if a == b else None for a, b in zip(results[::2], results[1::2], strict=True)]


def main():
    import pyarrow.parquet as pq

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("parquet", type=Path)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    runtimes = [args.baseline_python.resolve(), Path(sys.executable)]
    versions = [subprocess.check_output([p, "-Im", "verimath", "--version"], text=True).strip() for p in runtimes]
    field = select(args.parquet)  # Also verifies the source file digest.
    before, after = [enclosed(p, field) for p in runtimes]
    runs = []
    for exe, expected in zip(runtimes, (before, after), strict=True):
        worker = subprocess.run([exe, "-X", "utf8", __file__, "--time-field"], input=json.dumps(field).encode(),
                                capture_output=True, check=True, timeout=90)
        timing = json.loads(worker.stdout)
        assert timing["decisions"] == expected
        runs.append(timing)
    baseline, timed = runs
    field_changes = [dict(uuid=r["uuid"], model=r["model"], number=r["submitted"],
                          numeric=r["numeric"], before=a, after=b)
                     for r, a, b in zip(field, before, after, strict=True) if a != b]

    other = [r for r in pq.read_table(args.parquet).to_pylist() if not QUESTION.search(r["problem_statement"])]
    assert len(other) == 1052
    probes = [dict(expected="0", actual=r["model_output"], abs_tol=".01") for r in other]
    old, new = [cli(p, probes) for p in runtimes]
    changes = [dict(uuid=r["uuid"], model=r["model"], before=a, after=b)
               for r, a, b in zip(other, old, new, strict=True) if a != b]

    # Independently integrate (x^(1/3) + y^(1/3)) over [1,27] × [1,2].
    # The integral is 81/2 + 39 * 2^(1/3). The question asks for the value.
    integral_id = "ed054e0e-5292-4e76-a784-4603be66e688"
    row, = [r for r in other if r["uuid"] == integral_id and r["model"] == "Gemini-1.5-Pro"]
    bounds = [F(81, 2) + 39 * x for x in root_bounds(2, 3)]
    number = "71.53"
    assert bounds[0] - F(number) > F(".01") and row["label"] is False
    integral = dict(actual=row["model_output"], bounds=list(map(str, bounds)), abs_tol=".01")
    extracted = [decision(cli(p, [dict(expected=number, actual=integral["actual"], abs_tol=".000000001")])[0])
                 for p in runtimes]
    integral_grades = [enclosed(p, [integral])[0] for p in runtimes]
    report = dict(versions=versions, field_rows=len(field), before=baseline,
                  after=timed, field_changes=field_changes, other_rows=len(other), other_changes=changes,
                  integral=dict(uuid=integral_id, model=row["model"], bounds=integral["bounds"], submitted=number,
                                matches_submitted_number=extracted, grades=integral_grades))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("Numerical grades before:", baseline["numeric"])
    print("Numerical grades after: ", timed["numeric"])
    print(f'{timed["median_ms"]:.3f} ms median, {timed["p95_ms"]:.3f} ms p95 for {len(field)} full responses')
    print(f"{len(changes)} changed verdict records on {len(other)} other responses. Integral grades: {integral_grades}")


if __name__ == "__main__":
    if sys.argv[1:] == ["--time-field"]:
        print(json.dumps(measure(json.load(sys.stdin.buffer), "enclosure", True)))
    else:
        main()
