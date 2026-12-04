"""Compare named polynomial rules and independently check each changed development verdict."""
import re

import sympy as sp

from algebra_milestone_review import X, arithmetic
from development_delta import run_comparison, time_comparisons
from radicals import final_box
from verimath import Verifier


def read_rule(rule):
    text = re.sub(r"\\(?:left|right)\s*(?=[()])", "", rule.strip())
    m = re.fullmatch(r"([fgh])\s*\(\s*([a-z])\s*\)\s*=\s*(.+)", text, flags=re.S)
    if not m:
        raise ValueError("expected an explicit definition")
    name, param, body = m.groups()
    def normalize(token):
        if token[0].startswith("\\"):
            if token[0] not in (r"\frac", r"\dfrac", r"\tfrac", r"\times", r"\cdot"):
                raise ValueError("unexpected command in polynomial body")
            return token[0]
        if token[0] != param:
            raise ValueError("free parameter")
        return "x"
    body = re.sub(r"\\[a-zA-Z]+|[a-zA-Z]", normalize, body)
    return name, sp.Poly(arithmetic(body), X, domain=sp.QQ)


def audit(entry):
    actual = final_box(entry["actual"])
    if actual is None:
        raise ValueError("could not independently locate one terminal box")
    name, p = read_rule(entry["expected"])
    other, q = read_rule(actual)
    if name != other or (p - q).degree() > 0 or (p == q) != (entry["after"] == "equivalent"):
        raise ValueError("independent coefficients or domain check disagreed")
    grade = Verifier(completion=True)
    changed = actual + "+1"
    if (grade.verify(actual, entry["actual"]).equivalent is not True
            or grade.verify(changed, entry["actual"]).equivalent is not False
            or grade.verify(actual, "For positive inputs only.\n" + r"\boxed{" + actual + "}").equivalent is not None):
        raise ValueError("positive, negative or conditional control failed")


def timings(previous_python):
    cases = []
    for n in range(1, 17):
        for delta in (0, 1):
            expected = f"f(x)=(x-{n})^2"
            actual = f"f(t)=t^2-{2*n}t+{n*n+delta}"
            assert (read_rule(expected) == read_rule(actual)) is (delta == 0)
            cases.append((expected, actual, delta == 0))
    controls = [(f"({n}+x)^2", f"x^2+{2*n}x+{n*n+d}", d == 0) for n in range(1, 17) for d in (0, 1)]
    results, plain = time_comparisons(previous_python, cases, controls)
    return dict(rows=len(cases), equal=16, rounds=5, rules=results, unchanged_controls=plain)


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
