"""Independent real-domain checks for the opt-in rational-function rubric."""
import random

import pytest
import sympy as sp
from verimath import Verifier


def test_polynomial_guards_against_exact_real_roots():
    rng = random.Random(1729)
    x = sp.Symbol("x")
    grade = Verifier(answer_type="rational_function", cache_size=0)
    for _ in range(32):
        degree = rng.choice([2, 3, 4])
        p = x**degree + sum(rng.randint(-4, 4)*x**i for i in range(degree))
        center = rng.randint(-3, 3)
        # Shared real root and unequal multiplicities test the guard GCD.
        shared = x - center
        left = str(sp.expand(shared**2 * p)).replace("**", "^")
        right = str(sp.expand(shared * (x**2+1))).replace("**", "^")
        a = f"({left})/({left})"
        b = f"({right})/({right})"
        roots = set(sp.Poly(p, x).real_roots())
        equal = roots <= {sp.Integer(center)}
        assert grade.verify(a, b).equivalent is equal, (a, b, roots)
        assert grade.verify(b, a).equivalent is equal
        assert grade.verify(a, f"({a}) + 1/101").equivalent is False


@pytest.mark.parametrize(("a", "b", "equal"), [
    ("1/(1/(x-1))", "x-1", False),
    ("0*(1/x)", "0", False),
    ("x^0", "1", True),
    ("(x/x)^0", "1", False),
    ("x^(-2)", "1/x^2", True),
    ("1/x+1/(x+1)", "(2*x+1)/(x^2+x)", True),
    ("(1/x)/(1/x)", "x/x", True),
    ("(x^2-2)/(x^2-2)", "(x^4-4)/(x^4-4)", True),
    ("(x^4+1)/(x^4+1)", "1", True),
    ("(x/3+1)/(x-1)", "(x+3)/(3*x-3)", True),
])
def test_arithmetic_and_cancellation(a, b, equal):
    grade = Verifier(answer_type="rational_function")
    assert grade.verify(a, b).equivalent is equal
    assert grade.prepare(a).compare(grade.prepare(b)).equivalent is equal


@pytest.mark.parametrize("value", ["x=1", "|x|", "sqrt(x/x)", "y/y", "1/(x-x)", "(0/(x-x))^0"])
def test_unsupported_and_undefined_inputs(value):
    grade = Verifier(answer_type="rational_function")
    r = grade.verify("1", value)
    assert r.equivalent is None and r.side == "actual"


@pytest.mark.parametrize(("options", "text"), [
    ({"degree": 2}, "1/(x^3+1)"),
    ({"bits": 8}, "1/(257*x)"),
    ({"work": 40}, "(x^4+2*x+1)/(x^4+2*x+1)"),
])
def test_bounded_work_and_recovery(options, text):
    grade = Verifier(answer_type="rational_function", **options)
    result = grade.verify("1", text)
    assert result.status == "resource_limit_exceeded" and result.equivalent is None
    assert grade.verify("1", "1").equivalent is True


def test_batch_extraction_and_cross_domain_preparation():
    grade = Verifier(answer_type="rational_function", variable="θ", completion=True)
    results = grade.verify_batch([("1", r"Final: \boxed{\theta/\theta}."),
                                  ("1", r"Final: \boxed{1}.")])
    assert [r.equivalent for r in results] == [False, True]
    assert results[0].witness == "θ = 0"
    assert grade.prepare("1").compare(Verifier().prepare("1")).equivalent is None
