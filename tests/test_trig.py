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
    for actual in ("sin(30)", "cos(pi/11)", "tan(x)", "sin(x/x)", "sin(1+15°)",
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


def test_ungrouped_symbolic_calls_have_a_checked_right_boundary():
    for options, x in [({}, "x"), ({"variable": "t"}, "t"),
                       ({"variables": "theta"}, "theta"), ({"variables": "x,y"}, "y")]:
        grade = Verifier(**options)
        for name in ("sin", "cos"):
            function = f"{name}({x})"
            ref = grade.prepare(function)
            for actual in (f"{name} {x}", rf"\{name} {x}"):
                assert ref.verify(actual).equivalent is True
                assert grade.verify(actual, function + "+1").equivalent is False
                assert ref.verify("1+" + actual).equivalent is False
                for suffix in ("^2", f"*{x}", f"/{x}", f" cos {x}", "!", "'"):
                    assert ref.verify(actual + suffix).equivalent is None
            assert grade.verify(f"{function}^2", f"{name} {x}^2").equivalent is None
            assert grade.verify(f"{name}({x}^2)", f"{name} {x}^2").equivalent is None
        assert grade.verify(f"sin({x})+1", f"sin {x}+1").equivalent is True
        assert grade.verify(f"sin({x}+1)", f"sin {x}+1").equivalent is False

    grade = Verifier(variables="x,y")
    assert grade.verify("sin(x+y)", "(sin x)*(cos y)+(cos x)*(sin y)").equivalent is True
    assert grade.verify("cos(x-y)", "(cos x)*(cos y)-(sin x)*(sin y)").equivalent is False
    assert grade.verify("cos(x)", "diff(sin x,x)").equivalent is True
    assert grade.verify("0", "diff(sin x,y)").equivalent is True


def test_power_before_the_angle_applies_to_the_symbolic_function():
    for lhs, rhs in [
        ("1", r"\sin^2 x+\cos^{2}x"),
        ("sin(x)^3", "sin^3 x"),
        ("cos(2*x)", r"\cos^2 x-\sin^2 x"),
        ("2*cos(x)^2-1", r"\cos^2(x)-\sin^2(x)"),
        ("cos(x)^10", r"\cos^{10} x"),
        ("sin(x)^2", "(sin x)^2"),
        ("sin(2*x)", "diff(sin^2 x,x)"),
    ]:
        assert verify(lhs, rhs).equivalent is True, rhs
        assert verify(lhs + "+1", rhs).equivalent is False, rhs
    for actual in [r"\sin^2(30°)", "sin^0 x", "sin^{-1} x", "sin^-1 x", "cos^0.5 x",
                   r"\cos^12 x", r"\sin^{1/2}x", "sin^2 x^2", "sin^2(x)^2",
                   "tan^2 x", "asin^2 x", "sin^2 x*y", "sin^2 x/2", "sin^2 y"]:
        assert verify("1", actual).equivalent is None, actual
    for gap in ("\n", "\r\n", "\u2028", "\n" + r"\quad "):
        for text in ["sin@x", "sin@^2 x", "sin^@2 x", "sin^{2}@x", "sin^{@2}x"]:
            assert verify("0", text.replace("@", gap)).equivalent is None


def test_unambiguous_signed_arguments_are_bound_to_the_declared_symbol():
    for grade, x in [(Verifier(), "x"), (Verifier(variables="α,β"), r"\alpha")]:
        assert grade.verify(f"-sin({x})", f"sin -{x}").equivalent is True
        assert grade.verify(f"cos({x})", f"cos −{x}").equivalent is True
        assert grade.verify(f"-cos({x})", f"cos +{x}").equivalent is False
        for sign in ("- ", "+ ", "-\n", "−\u2028", "--", "-+"):
            assert grade.verify("1", f"sin {sign}{x}").equivalent is None
        assert grade.verify("1", rf"\cos^{{2}}{x}+\sin^{{2}}{x}").equivalent is True
    for syntax, key in [("set", "{0}"), ("tuple", "(1,2)"), ("complex", "0"),
                        ("count", "1"), ("interval", "[0,1]"), ("rational_function", "x")]:
        assert Verifier(answer_type=syntax).verify(key, "sin x").equivalent is None


def test_symbolic_trig_call_context_and_resource_limits():
    grade = Verifier(completion=True)
    for body in ["sin x", r"\sin^1 x", "sin^{1}(x)"]:
        submitted = rf"\boxed{{{body}}}"
        assert grade.verify("sin(x)", "Final answer: " + submitted).equivalent is True
        assert grade.verify("cos(x)", submitted).equivalent is False
        for prefix in ["Angles in degrees.", "Take x=1.", "x>0.", "The solution is 1.",
                       "Discard this result.", "Result: cos(x)", "We guess this is correct."]:
            assert grade.verify("sin(x)", prefix + "\n" + submitted).equivalent is None
    assert verify("1", "sin^2(30)").equivalent is None
    radians = Verifier(variables="x,y")
    assert radians.verify("sin(30)^2", "sin^2(30)").equivalent is True
    assert radians.verify("sin(x)^2", "sin^2(-x)").equivalent is True
    assert radians.verify("sin(x)^2", "sin^2 -x").equivalent is None
    for cap in ({"tokens": 3}, {"depth": 1}, {"work": 55}):
        grade = Verifier(**cap)
        result = grade.verify("1", "sin^{4} ((x))+cos^4 x")
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual")
        assert grade.verify("0", "0").equivalent is True


def test_symbolic_trig_powers_match_independent_multiple_angle_expansions():
    from math import comb

    # Integer coefficients from (cos x + i sin x)^n.
    grade = Verifier()
    for n in range(1, 8):
        for parity, name in enumerate(("cos", "sin")):
            terms = []
            for j in range(parity, n + 1, 2):
                c = (-1) ** (j // 2) * comb(n, j)
                powers = [f"({f}^{k} x)" for f, k in (("sin", j), ("cos", n - j)) if k]
                terms.append("*".join([str(c), *powers]))
            expression = "+".join(terms)
            reference = grade.prepare(f"{name}({n}*x)")
            assert reference.verify(expression).equivalent is True
            assert reference.verify(expression + "+1/13").equivalent is False
