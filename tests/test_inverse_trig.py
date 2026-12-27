"""Exact principal branches, independently evaluated from each angle's range."""
import pytest
import sympy as sp
from verimath import Verifier


@pytest.mark.parametrize("name,steps,function", [
    ("arcsin", range(-6, 7), sp.sin),
    ("arccos", range(13), sp.cos),
    ("arctan", range(-5, 6), sp.tan),
])
def test_entire_principal_grid(name, steps, function):
    grade = Verifier(cache_size=0)
    for step in steps:
        angle = step * sp.pi / 12
        value = sp.latex(sp.expand_trig(function(angle)))
        expression = rf"\{name}\left({value}\right)"
        assert grade.verify(sp.latex(angle), expression).equivalent is True, expression
        assert grade.verify(sp.latex(angle + 2 * sp.pi), expression).equivalent is False


@pytest.mark.parametrize("name", [
    "arctg", r"\arctg", r"\operatorname{arctg}", r"\operatorname{arctan}", r"\operatorname{atan}",
])
def test_alternate_arctangent_names_keep_the_principal_branch(name):
    grade = Verifier()
    assert grade.verify("-pi/4", f"{name}(-1)").equivalent is True
    assert grade.verify("3*pi/4", f"{name}(-1)").equivalent is False
    assert grade.verify("2/(1+4*x^2)", f"diff({name}(2*x),x)").equivalent is True
    assert grade.verify("0", f"diff({name} x,x)").equivalent is None
    assert grade.verify("0", r"diff(\operatorname{arctgx}(x),x)").equivalent is None


def test_signed_rational_triangle_and_revolutions():
    # The acute angle in a rational right triangle is fixed by any two sides.
    grade = Verifier()
    for m, n in [(2, 1), (3, 2), (7, 3)]:
        a, b, h = m*m-n*n, 2*m*n, m*m+n*n
        ref = f"acos({b}/{h})"
        for turns in [-3, -1, 0, 1, 4]:
            lhs = f"({turns}*pi/2)+{ref}"
            rhs = f"({turns}*pi/2)-asin(-{a}/{h})"
            assert grade.verify(lhs, rhs).equivalent is True
            assert grade.verify(lhs, f"2pi+({rhs})").equivalent is False
        assert grade.verify(f"atan({a}/{b})", ref).equivalent is True
        assert grade.verify(f"atan(-{a}/{b})", ref).equivalent is False


def test_invalid_input_and_budget_recovery():
    grade = Verifier(completion=True)
    text = "解答\n" + r"\boxed{\arccos(-1-1/10^30)}"
    r = grade.verify("0", text)
    assert (r.status, r.side, r.offset) == ("inconclusive", "actual", text.encode().index(b"\\arccos"))
    assert grade.verify("asin(2)", "asin(2)").equivalent is None
    assert grade.verify("1", "asin(2)^0").equivalent is None
    limited = Verifier(work=60)
    assert limited.verify("0", "asin((sqrt(6)-sqrt(2))/4)").status == "resource_limit_exceeded"
    assert limited.verify("0", "0").equivalent is True
