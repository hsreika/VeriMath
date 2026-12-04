"""Replay matrix-valued OpenR1 answers and check their sources with independent exact arithmetic."""
import re
import json
from pathlib import Path
import statistics
import subprocess
import sys

import sympy as sp

from algebra_milestone_review import arithmetic
from development_delta import run_comparison, time_comparisons
from radicals import final_box
from verimath import Verifier


LITERAL = re.compile(r"\\begin\{([bp]matrix|array)\}(?:\{[crl]+\})?(.*?)\\end\{\1\}", re.S)


def matrix(text):
    text = text.strip()
    if text.startswith("(") and text.endswith(")"):
        text = text[1:-1].strip()
    match = LITERAL.fullmatch(text)
    if not match:
        raise ValueError("expected a complete matrix literal")
    return sp.Matrix([[arithmetic(cell) for cell in row.split("&")]
                      for row in match[2].split(r"\\")])


def source_result(question):
    operands = [m[0] for m in LITERAL.finditer(question)]
    if len(operands) == 2 and "find $AB$" in question:
        return matrix(operands[0]) * matrix(operands[1])
    if len(operands) == 1 and r"\right)^{3}" in question:
        return matrix(operands[0]) ** 3
    if len(operands) == 3 and "(MN)^{-1}=" in question and "find the matrix M" in question:
        return matrix(operands[2]).inv() * matrix(operands[1]).inv()
    raise ValueError("source mathematics needs independent review")


def render(rows):
    return r"\begin{bmatrix}" + r"\\".join("&".join(map(str, row)) for row in rows) + r"\end{bmatrix}"


def audit(entry):
    answer = final_box(entry["actual"])
    if answer is None or entry["after"] != "equivalent":
        raise ValueError("expected a newly accepted terminal matrix")
    result = source_result(entry["problem"])
    if matrix(answer) != result or matrix(entry["expected"]) != result:
        raise ValueError("source calculation, key and submission disagree")
    changed = result.copy()
    changed[0, 0] += 1
    other = render(changed.tolist())
    visible = entry["actual"].split("</think>")[-1]
    if (Verifier(completion=True).verify(other, entry["actual"]).equivalent is not None
            or Verifier(answer_type="matrix", completion=True).verify(other, entry["actual"]).equivalent is not False
            or Verifier(completion=True).verify(answer, "Final answer: 1.\n" + visible).equivalent is not None):
        raise ValueError("matrix mutation or conflicting conclusion was graded incorrectly")


def timings(previous_python):
    cases = []
    for i in range(-8, 8):
        a, b = sp.Matrix([[i, 2], [-1, i+1]]), sp.Matrix([[2, -3], [i, 0]])
        for op, result in [("*", a*b), ("-", a-b)]:
            cases.append((render(result.tolist()), render(a.tolist()) + op + render(b.tolist()), True))
    controls = [(f"(x+{i})^2", f"x^2+{2*i}x+{i*i+d}", d == 0)
                for i in range(1, 17) for d in (0, 1)]
    focused, scalar = time_comparisons(previous_python, cases, controls)
    # Interleave fresh processes to distinguish small scalar differences from clock variation.
    processes = {"previous": [], "development": []}
    for name in ("previous", "development", "development", "previous",
                 "development", "previous", "previous", "development"):
        exe = previous_python if name == "previous" else sys.executable
        worker = Path(__file__).with_name("trig.py")
        result = json.loads(subprocess.check_output(
            [exe, worker, "--worker", "verimath", "--rounds", "51"],
            input=json.dumps(controls).encode(), timeout=120))
        if result["outcomes"] != {"correct": len(controls)}:
            raise ValueError("scalar control changed")
        processes[name].append(result)
    return dict(rows=len(cases), equivalent_pairs=len(cases), rounds=5,
                matrix_expressions=focused, scalar_controls=scalar, scalar_processes=processes,
                scalar_median_throughput={name: statistics.median(r["pairs_per_second"] for r in runs)
                                          for name, runs in processes.items()})


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
