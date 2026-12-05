"""Run VeriMath's shared correctness, timing, dataset and integration suites from a checkout."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from measurements import new_run

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
# Files used for user examples and published tests keep their established paths.
CASES = {
    "algebra": "assignments cartesian-lines greek-variables multivariate named-affine named-polynomials named-systems polynomial-definitions rational-functions",
    "functions": "complex exponential-values inverse-trig logarithms marked-angles periodic",
    "structures": "finite-set-operations listed-sets matrices tuple-sets",
    "measurement": "marked-percentages measured-quantities",
    "grading": "binary-answers boxed-operands choice-conclusions grading-rubrics statement-choices",
}
INTEGRATIONS = {
    "trl": "examples/trl_cpu_smoke.py",
    "datasets": "benchmarks/dataset_rubrics.py",
    "lm-eval": "benchmarks/lm_eval_gsm8k.py",
    "verl": "examples/verl_cpu_smoke.py",
}


def check(groups, rust):
    total = 0
    for group in groups:
        for name in CASES[group].split():
            path = ROOT / "examples" / f"{name}.jsonl"
            rows = [json.loads(line) for line in path.read_bytes().splitlines()]
            if not rows or any("expected_decision" not in row for row in rows):
                raise ValueError(f"Expected a three-way label in every row of {path}")
            commands = [[sys.executable, "-m", "verimath"]]
            if rust:
                commands.append(["cargo", "run", "--quiet", "--locked", "-p", "verimath", "--"])
            for command in commands:
                subprocess.run([*command, "check-labels", path], cwd=ROOT, check=True)
            total += len(rows)
    print(f"{total} labelled cases passed on each selected interface.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    suites = parser.add_subparsers(dest="suite", required=True)
    checks = suites.add_parser("correctness", help="check labelled match, difference and review fixtures")
    checks.add_argument("--group", action="append", choices=CASES)
    checks.add_argument("--rust", action="store_true", help="also run the Rust CLI")
    compare = suites.add_parser("compare", help="run the isolated competitor suite and public contract")
    compare.add_argument("--engine", action="append", choices=("verimath", "fraction", "sympy", "math-verify", "mathhook", "texform"))
    compare.add_argument("--rounds", type=int, default=7)
    for name, description in (("replay", "verify the pinned corpus and its held-out partition"),
                              ("performance", "interleave two engines on fixed latency and throughput workloads")):
        task = suites.add_parser(name, help=description)
        task.add_argument("shards", type=Path)
        if name == "performance":
            task.add_argument("baseline_python", type=Path)
    integration = suites.add_parser("integration", help="exercise a real integration with its dependencies installed")
    integration.add_argument("adapter", choices=INTEGRATIONS)
    integration.add_argument("options", nargs=argparse.REMAINDER, help="arguments for the adapter check")
    args = parser.parse_args()
    if args.suite == "correctness":
        check(dict.fromkeys(args.group or CASES), args.rust)
        return
    if args.suite == "integration":
        subprocess.run([sys.executable, ROOT / INTEGRATIONS[args.adapter], *args.options], cwd=ROOT, check=True)
        return
    report = new_run(args.suite) / "report.json"
    if args.suite == "compare":
        engines = list(dict.fromkeys(["verimath", *(args.engine or ["fraction"])]))
        command = [HERE / "run.py", "--rounds", str(args.rounds), "--check-contract", "--output", report]
        for engine in engines:
            command.extend(["--engine", engine])
    elif args.suite == "replay":
        command = [HERE / "openr1_full.py", args.shards.resolve(), "--output", report]
    else:
        command = [HERE / "release_workloads.py", args.shards.resolve(), args.baseline_python.resolve(), report]
    print(f"Report: {report}", flush=True)
    subprocess.run([sys.executable, *command], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
