"""Independently audit affine Cartesian line equations on the pinned development split."""
import re
from functools import lru_cache

import sympy as sp

from algebra_milestone_review import X, arithmetic
from development_delta import run_comparison, time_comparisons
from radicals import final_box
from verimath import Verifier


def coefficients(text):
    m = re.fullmatch(r"\s*y\s*=\s*(.+)", text, flags=re.S)
    if not m:
        raise ValueError("missing dependent coordinate or complete equality")
    body = re.sub(r"\\(?:left|right)\s*(?=[()])", "", m[1])
    p = sp.Poly(arithmetic(body), X, domain=sp.QQ)
    if p.degree() > 1:
        raise ValueError("expected an affine expression")
    return p.nth(1), p.nth(0)


@lru_cache(maxsize=1)
def source_lines():
    """Re-derive the separate source-question result for every changed development prompt."""
    x = X
    # Here the question defines f(x) = x³ + 2 f'(1) x². With a = f'(1),
    # differentiating at 1 gives a = 3 + 4a, hence a = -1.
    tangents = {
        "d450bfb32a51ecfb": (x**3+x+1, 1),
        "6b25f1637afedd3d": (2*sp.log(x)+x**2, 1),
        "525d191ff6029472": (x*sp.log(x), 1),
        "81aa78ebcc69b804": (x**3-x+3, 1),
        "c2c755bed5dee0fc": (sp.exp(x-1), 1),
        "b5178df09d76ce8f": (-x**2+8*x, 1),
        "56aa1f6cc1ba30d5": (sp.exp(x)*(2*x-1), 0),
        "3cf41c58caff846a": (x**3-x**2/2-2*x, 2),
        "7196d4857aadcd58": (x**3-2*x**2, 1),
        "60aea0a444191bdc": (x**3-2*x**2, 1),
        "edd7d829183c7e8c": (-x**3+4*x, 1),
        "b03c971f5997bb8f": (-5*sp.exp(x)+3, 0),
        "b66330d0e25a1061": (x-2*sp.log(x), 1),
    }
    # The remaining prompt asks for a parallel line through (1, 1).
    result = {"808a5e1e0b3cff94": (4, 1 - 4*1)}
    for identifier, (curve, at) in tangents.items():
        m = curve.diff(x).subs(x, at)
        result[identifier] = (m, curve.subs(x, at) - m*at)
    return result


def audit(e):
    box = final_box(e["actual"])
    if box is None:
        raise ValueError("expected a terminal equation box")
    reference, submitted = coefficients(e["expected"]), coefficients(box)
    if reference != source_lines()[e["question_sha256"][:16]]:
        raise ValueError("key differs from the line independently derived from the source question")
    if reference[0] != submitted[0] or (reference == submitted) != (e["after"] == "equivalent"):
        raise ValueError("different slopes or independent line comparison disagreed")
    grade = Verifier(completion=True)
    restricted = "For x>0 only.\n" + r"The equation of the line is \boxed{" + box + "}"
    mixed = box.replace("y", "f(x)", 1)
    if (grade.verify(box, e["actual"]).equivalent is not True
            or grade.verify(box + "+1", e["actual"]).equivalent is not False
            or grade.verify(mixed, e["actual"]).equivalent is not None
            or grade.verify(box, restricted).equivalent is not None):
        raise ValueError("line identity, parallel, mixed-type or restriction control failed")


def timings(previous):
    rows = []
    for m in range(1, 17):
        for d in (0, 1):
            a, b = f"y={m}*(x-2)", f"y={m}x-{2*m}+{d}"
            assert (coefficients(a) == coefficients(b)) is (d == 0)
            rows.append((a, b, d == 0))
    controls = [(a[2:], b[2:], label) for a, b, label in rows]
    results, plain = time_comparisons(previous, rows, controls)
    return dict(rows=len(rows), equal=16, rounds=5, lines=results, scalar_controls=plain)


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
