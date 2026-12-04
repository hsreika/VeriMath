"""Exact special angles, independently evaluated with SymPy."""
import pytest
import sympy as sp
from hypothesis import given, settings, strategies as st
from verimath import Verifier, verify


@pytest.mark.parametrize("name", ["sin", "cos", "tan"])
def test_complete_period_against_sympy(name):
    grader = Verifier(cache_size=0)
    for step in range(24):
        exact = getattr(sp, name)(step * sp.pi / 12)
        for expression in (f"{name}({step}*pi/12)", rf"\{name} {step * 15}^{{\circ}}"):
            if exact == sp.zoo:
                assert grader.verify(expression, "0").status == "inconclusive"
            else:
                ref = grader.prepare(expression)
                canonical = str(sp.expand(sp.radsimp(exact)))
                assert ref.verify(canonical).equivalent is True
                assert ref.verify(f"({canonical})+1/100000").equivalent is False


@settings(max_examples=90, deadline=None, derandomize=True)
@given(st.integers(-10**65, 10**65), st.integers(-23, 23), st.sampled_from(("sin", "cos", "tan")))
def test_signed_periods_and_large_angles(turns, step, name):
    actual = f"{name}({360 * turns + 15 * step}°)"
    expected = rf"\{name}\left(\frac{{{step + 24 * turns}\pi}}{{12}}\right)"
    canonical = getattr(sp, name)(step * sp.pi / 12)
    if canonical == sp.zoo:
        assert verify("0", actual).status == verify("0", expected).status == "inconclusive"
    else:
        assert verify(actual, str(canonical)).equivalent is True
        assert verify(expected, str(canonical)).equivalent is True


def test_grouping_powers_and_exact_arithmetic():
    for key, actual in [
        ("-1", r"\sin\frac{3\pi}{2}"), ("-1", r"\cos\pi"), ("1/4", "sin(pi/6)^2"),
        ("0", "cos(-90.00°)"), ("-1", r"2\sin{-30^\circ}"),
        ("1", "sin(π/12)^2+cos(π/12)^2"), ("1/4", r"\frac{1}{2}\cos 60°"),
        ("x", "tan(pi/4)*x"), ("1", "cos(sin(0))"), ("sqrt(2)+sqrt(6)", "4cos(15°)"),
        ("x", "x cos(0)"), ("3/2", r"\sqrt{3}\sin(60°)"), ("1/4", "sin(30°)cos(60°)"),
    ]:
        assert verify(key, actual).equivalent is True, actual


def test_uncertainty_and_function_operand_extraction():
    for actual in ("sin(30)", "cos(pi/11)", "sin(x)", "sin(x/x)", "sin(1+15°)",
                   "sin(15°+15)", "tan(89.99°)", "sin(π/6", "sin()", "cos 60",
                   r"\sin^{-1}(1)", r"\sin^2(30°)", r"\sin 30^\circ/2", r"\sin\frac{\pi}{6}^2",
                   r"\cos 60^\circumference", r"\sin 30° x", "1/2cos(0)", "2\ncos(0)",
                   "sin\n30°", "cos tan(0)", "30°"):
        assert verify("0", actual).equivalent is None, actual
    for actual in ("tan(90°)", "tan(-3*pi/2)", "0*tan(270°)", "tan(90°)^0", "sin(0/0)"):
        assert verify("0", actual).status == "inconclusive", actual
    grader = Verifier(completion=True)
    for name in ("sin", "cos", "tan"):
        for text in (rf"{name} \boxed{{0}}", rf"\{name}\boxed{{0}}", rf"{name}(\boxed{{0}})"):
            assert grader.verify("0", text).equivalent is None
    assert grader.verify("0", r"On this mountain \boxed{0}").equivalent is True
    assert grader.verify("1/2", r"Final: \boxed{\sin{30^\circ}}.").equivalent is True


def test_trig_limits_recovery_and_diagnostic_position():
    grader = Verifier(bits=32, completion=True)
    text = "解答\n" + r"\boxed{cos(123456789012345678901234567890°)}"
    verdict = grader.verify("0", text)
    assert (verdict.status, verdict.side, verdict.offset) == (
        "resource_limit_exceeded", "actual", text.encode().index(b"12345"))
    assert grader.verify("1", r"\boxed{cos(0)}").equivalent is True
    assert Verifier(depth=3).verify("1", "cos(sin(sin(sin(0))))").status == "resource_limit_exceeded"
    assert Verifier(tokens=4).verify("1", "cos(pi/6)").status == "resource_limit_exceeded"
    assert Verifier(work=12).verify("1", "cos(pi/12)").status == "resource_limit_exceeded"
