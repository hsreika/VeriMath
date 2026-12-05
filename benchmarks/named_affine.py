"""Check two-term named affine identities and independently replay every changed verdict."""
import re

import sympy as sp

from algebra_milestone_review import X, arithmetic
from development_delta import run_comparison, time_comparisons
from radicals import final_box
from verimath import Verifier


def certificate(source):
    letters = set(re.findall(r"[a-zA-Z]", source))
    if len(letters) != 1:
        raise ValueError("expected one explicit parameter")
    name, = letters
    body = source.replace(name, "x").replace("×", "*").replace("·", "*")
    expr = sp.Poly(arithmetic(body), X, domain=sp.ZZ)
    if expr.degree() != 1 or expr.eval(0) == 0:
        raise ValueError("expected an affine polynomial with nonzero intercept")
    return name, expr.eval(0), expr.eval(1)


def audit(entry):
    raw = final_box(entry["actual"])
    if raw is None:
        raise ValueError("expected one independently readable terminal box")
    name, intercept, at_one = certificate(raw)
    if certificate(entry["expected"]) != (name, intercept, at_one) or entry["after"] != "equivalent":
        raise ValueError("different names or evaluations at zero and one")
    grade = Verifier(completion=True)
    other = "k" if name != "k" else "n"
    slope = at_one - intercept
    shifted = f"{slope}{name}{int(3 * intercept):+}"
    conflict = entry["actual"].split("</think>")[-1]
    for key, response, expected in [
        (raw, entry["actual"], True),
        (shifted, entry["actual"], None),
        (raw.replace(name, other), entry["actual"], None),
        (raw, "Final answer: 3.\n" + conflict, None),
        (raw, "Only for even inputs.\nThe final answer is " + r"\boxed{" + raw + "}.", None),
    ]:
        if grade.verify(key, response).equivalent is not expected:
            raise ValueError("failed positive, shifted, renamed, conflicting or conditional control")


def timings(previous_python):
    rows = []
    for name in ("a", "k", "n", "p"):
        for slope in (1, 2, 5, 7):
            for intercept in (-3, 4):
                key = f"{slope}{name}{intercept:+}"
                submission = f"{intercept}+{slope}*{name}"
                assert certificate(key) == certificate(submission)
                rows.append((key, submission, True))
    controls = [(f"({i}+x)^2", f"x^2+{2*i}x+{i*i+d}", d == 0)
                for i in range(1, 17) for d in (0, 1)]
    focused, plain = time_comparisons(previous_python, rows, controls)
    return dict(rows=len(rows), equivalent_pairs=len(rows), rounds=5,
                affine_identities=focused, scalar_controls=plain)


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
