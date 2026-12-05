"""Verify exact percent magnitudes and audit every changed OpenR1 development verdict."""
from fractions import Fraction
import json
import re
from statistics import median
import subprocess
import sys

from development_delta import run_comparison, time_comparisons
from functions_milestone_review import scalar
from openr1_compare import HERE
from radicals import final_box
from verimath import Verifier


LABEL = r"(?:\\(?:text|mathrm)\{\s*(?:\\?%|％|percent)\s*\}|\\?%|％|percent)"


def magnitude(text):
    m = re.fullmatch(r"(.+?)\s*(?:\\[,;:]|\\quad|~)?\s*" + LABEL, text.strip(), re.S)
    if not m:
        raise ValueError("expected one explicit percent unit")
    return scalar(m[1].strip())


def final_percentage(text):
    body = final_box(text)
    if body is not None:
        return magnitude(body)
    visible = text.split("</think>")[-1].strip()
    if visible.count(r"\boxed{") == 1:
        # A single signed decimal in a box, with the percent label immediately
        # inside or outside its enclosing math span.
        box = re.search(r"\\boxed\{([+-]?(?:\d+(?:\.\d+)?|\.\d+))\}\s*(?:\\\)|\\\]|\$+)?\s*"
                        r"(?:\\[,;:]|\\quad|~)?\s*(" + LABEL + r")\s*(?:\\\)|\\\]|\$+)?\.?$", visible)
        if box:
            return magnitude(box[1] + box[2])
    raise ValueError("could not independently read one terminal marked percentage")


def audit(e):
    a, b = magnitude(e["expected"]), final_percentage(e["actual"])
    equal = (a - b).equals(0)
    if equal is None or bool(equal) != (e["after"] == "equivalent"):
        raise ValueError("independent exact percentage disagreed")
    if not b.is_Rational:
        raise ValueError("review nonrational controls separately")
    def marked(q):
        return rf"\frac{{{q.p}}}{{{q.q}}}\%"
    v = Verifier(completion=True)
    if (v.verify(marked(b), e["actual"]).equivalent is not True
            or v.verify(marked(b+1), e["actual"]).equivalent is not False
            or v.verify(str(b), e["actual"]).equivalent is not None):
        raise ValueError("matching, shifted or missing-scale control failed")


def timings(previous):
    rows = []
    for n in range(-7, 9):
        for delta in (0, 1):
            q = Fraction(n + delta, 4)
            rows.append((rf"\frac{{{n}}}{{4}}\%", f"{float(q):.2f} percent", delta == 0))
    controls = [(f"{n}/4", f"{2*n}/{8}", True) for n in range(1, 17)]
    focused, unchanged = time_comparisons(previous, rows, controls)
    # The short control sweep has only 80 measurements. Also run balanced
    # separate processes long enough to observe sustained scalar throughput.
    batch = json.dumps(controls * 32).encode()
    runs = {"previous": [], "development": []}
    for name in ("previous", "development", "development", "previous",
                 "development", "previous", "previous", "development"):
        exe = previous if name == "previous" else sys.executable
        result = json.loads(subprocess.check_output(
            [exe, HERE / "trig.py", "--worker", "verimath", "--rounds", "9"],
            input=batch, timeout=180))
        assert result["outcomes"] == {"correct": 512}
        runs[name].append(result)
    sustained = {name: dict(median_pairs_per_second=median(r["pairs_per_second"] for r in measurements),
                            median_p95_us=median(r["per_pair"]["p95_us"] for r in measurements),
                            runs=measurements) for name, measurements in runs.items()}
    return dict(rows=len(rows), equal=16, rounds=5, marked_percentages=focused,
                scalar_controls=unchanged, sustained_scalar_controls=sustained)


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
