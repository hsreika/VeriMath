"""Exact symbolic phase sums, independent identities and resource boundaries."""
from math import comb, factorial

from verimath import Verifier


def test_real_identities_distinguish_functions_even_at_equal_sample_points():
    v = Verifier()
    for expected, actual in [
        ("1", "sin(x)^2+cos(x)^2"),
        ("cos(2*x)", "2*cos(x)^2-1"),
        ("sin(3*x)", r"3\sin(x)-4\sin(x)^3"),
        ("exp(x^2-1)", r"\exp\left((x-1)*(x+1)\right)"),
        ("exp(1)", "exp(x)*exp(1-x)"),
        ("exp(-3*x)/2", "exp(-x)/(2*exp(2*x))"),
        ("exp(x)", "exp(x+1)/ⅇ"),
        ("exp(x)^(-3)", "exp(-3*x)"),
    ]:
        key = v.prepare(expected)
        assert key.verify(actual).equivalent is True, actual
        assert key.verify(f"({actual})+1/999999999").equivalent is False, actual
    # Division by an arbitrary sum of exponentials is outside this fragment.
    assert v.verify("1/(ⅇ+1)", "(exp(x)-exp(x)+1)/(exp(1)+1)").equivalent is None
    assert v.verify("sin(x)", "x").equivalent is False
    for scalar in ("exp(1)", "exp(1)/(ⅇ+1)"):
        for formula in ("exp(x)", "x*exp(1)", "sin(x)"):
            assert v.verify(scalar, formula).equivalent is None
            assert v.verify(formula, scalar).equivalent is None
    assert Verifier(variables="x").verify("exp(1)", "exp(x)").equivalent is False
    assert v.verify("exp(x)", "exp(x)+x*(x-1)*(x+1)").equivalent is False
    assert v.verify("1", "sin(x)^2+cos(2*x)^2").equivalent is False


def test_chain_product_and_mixed_partials():
    v = Verifier(variables="x,y")
    for expected, actual in [
        ("sin(x+y)", "sin(x)*cos(y)+cos(x)*sin(y)"),
        ("cos(x-y)", "cos(x)*cos(y)+sin(x)*sin(y)"),
        ("2*x*y*cos(x^2*y)", "diff(sin(x^2*y),x)"),
        ("(1+x*y)*exp(x*y)", "diff(diff(exp(x*y),y),x)"),
        ("y^2*exp(x*y)", "diff(exp(x*y),x,2)"),
        ("(cos(x)-sin(x))/exp(x)", "diff(sin(x)/exp(x),x)"),
        ("0", "diff(x^3*sin(y),x,4)"),
        ("2*exp(y)*sin(y)", "integrate(exp(y)*sin(y),x,-1,1)"),
        ("(exp(2)-1)/2", "integrate(exp(2*x),x,0,1)"),
        ("cos(y)-cos(1+y)", "integrate(sin(x+y),x,0,1)"),
        ("sin(1)-cos(1)", "integrate(x*sin(x),x,0,1)"),
        ("1-exp(1)*(cos(1)+sin(1))", "integrate(2*exp(x)*cos(x),x,1,0)"),
    ]:
        assert v.verify(expected, actual).equivalent is True, actual
        assert v.verify(expected, actual + "+x").equivalent is False, actual


def test_substitution_rewrites_coefficients_and_angles_simultaneously():
    v = Verifier(variables="y,x")
    for expected, actual in [
        ("y*exp(2*y+x)*sin(y-x)", "subs(x*exp(2*x+y)*sin(x-y),x,y,y,x)"),
        ("exp(y)", "subs(exp(x),x,y,y,1)"),
        ("exp(1)", "subs(subs(exp(x),x,y),y,1)"),
        ("0", "subs(exp(x*y)-exp(y^2),x,y)"),
        ("0", "subs(exp((x-y)^16)-1,x,y)"),
        ("2*cos(x)", "subs(cos(x+y)+cos(x-y),y,0)"),
        ("sin(1)+1", "subs(exp(x*y)+sin(x+y),x,1,y,0)"),
        ("y^2*sin(y^2+x+1)", "subs(x*sin(x+y),x,y^2,y,x+1)"),
        ("exp(x)", "subs(exp(x),x,(x^3+x)/(x^2+1))"),
        ("2*x*cos(x^2)", "diff(subs(sin(x),x,x^2),x)"),
        ("cos(x^2)", "subs(diff(sin(x),x),x,x^2)"),
        ("sin(2*y+1)-sin(2*y)", "subs(integrate(cos(x+y),x,0,1),y,2*y)"),
    ]:
        assert v.prepare(expected).verify(actual).equivalent is True, actual
        assert v.verify(actual, expected).equivalent is True, actual
        assert v.verify(actual, f"({expected})+1/7").equivalent is False, actual
    assert v.verify("exp(1)", "subs(exp(x),x,y,y,1)").equivalent is False
    assert v.verify("cos(x^2)", "diff(subs(sin(x),x,x^2),x)").equivalent is False


def test_substitution_cannot_erase_holes_or_change_angle_units():
    v = Verifier(variables="x,y")
    for expected, actual in [
        ("exp(x+1)", "subs(exp(x),x,(x^2-1)/(x-1))"),
        ("0", "subs(sin(x)-sin(x),x,x/x)"),
        ("1", "subs(exp(x),x,0*(1/x))"),
        ("exp(x)", "subs(exp(x),y,1/y)"),
        ("exp(x)", "subs(exp(x),y,1/(y^2+1))"),
        ("exp(1)", "subs(exp(x/x),x,1)"),
        ("0", "subs(sin(x),x,sin(x))"),
        ("1/2", "subs(sin(x),x,pi/6)"),
        ("exp(1)", "subs(exp(x),x,0,x,1)"),
    ]:
        assert v.verify(expected, actual).equivalent is None, actual
    boxed = "<think>β</think>\n" + r"Final answer: \boxed{subs(exp(x),x,0,y,1/y)}"
    result = Verifier(completion=True, variables="x,y").verify("1", boxed)
    assert result.equivalent is None and result.side == "actual"
    assert result.offset == boxed.encode().index(b"1/y")
    # Specializing the variable of a radian function does not introduce
    # a degree sign, even when the standalone angle would be ambiguous.
    automatic = Verifier()
    assert automatic.verify("1/2", "sin(30)").equivalent is None
    assert automatic.verify("1/2", "subs(sin(x),x,30)").equivalent is False
    assert automatic.verify("integrate(cos(x),x,0,30)", "subs(sin(x),x,30)").equivalent is True


def test_limits_on_analytic_substitution_apply_before_and_after_composition():
    v = Verifier(variables="x,y", degree=6)
    assert v.verify("exp(y^6)", "subs(exp(x^3*y^3),x,y)").equivalent is True
    assert v.verify("exp(y^6)", "subs(exp(x^3),x,y^2)").equivalent is True
    for actual in [
        "subs(exp(x^7),x,1)", "subs(exp(x),y,y^7)",
        "subs(exp(x^3),x,y^3)", "subs(x^3*cos(x),x,y^3)",
    ]:
        assert v.verify("1", actual).status == "resource_limit_exceeded", actual


def test_leibniz_rule_independent_integer_coefficients():
    v = Verifier()
    for n in (0, 1, 2, 3, 5, 9, 30, 128):
        for degree in (0, 1, 4):
            terms = [
                f"{comb(n,k)*factorial(degree)//factorial(degree-k)}*x^{degree-k}"
                for k in range(min(n, degree)+1)
            ]
            lhs = "exp(x)*(" + "+".join(terms) + ")"
            rhs = f"diff(x^{degree}*exp(x),x,{n})"
            assert v.verify(lhs, rhs).equivalent is True
            assert v.verify(lhs + "-1", rhs).equivalent is False


def test_angles_domains_and_poles_are_never_guessed():
    v = Verifier()
    assert v.verify("1/2", "sin(30°)").equivalent is True
    assert v.verify("1/2", "sin(30)").equivalent is None
    declared = Verifier(variables="x")
    assert declared.verify("1/2", "sin(30)").equivalent is False
    assert declared.verify("sin(1/2)", "sin(0.5)").equivalent is True
    assert declared.verify("exp(1/2)-1", "integrate(exp(x),x,0,1/2)").equivalent is True
    for grader in (v, declared):
        for bad in ("sin(x)/sin(x)", "exp(x/x)", "sin(x^-1)^0", "exp(1/x)^0",
                    "0*exp(sqrt(x))", "0*exp(ln(x))", "exp(x^2)/x", "tan(x)",
                    "1+0*(cos(x)/cos(x))", "exp(x)=1", "cos(x)<1",
                    "diff(exp(1/x),x,0)", "integrate(sin(1/x),x,1,1)"):
            assert grader.verify("1", bad).equivalent is None, bad


def test_elementary_limits_and_extraction():
    for options, formula in [
        (dict(bits=1), "sin(x)"), (dict(degree=2), "exp(x^3)"),
        (dict(degree=2), "diff(exp(x^2),x,3)"), (dict(depth=0), "exp(x)"),
        (dict(tokens=3), "sin(x)"), (dict(work=1), "cos(x)^2+sin(x)^2"),
        ({}, "diff(exp(x),x,129)"), ({}, "sin(x)^4294967295"),
        (dict(work=1000000), "*".join(f"(1+exp({2**k}*x))" for k in range(8))),
    ]:
        v = Verifier(**options)
        assert v.verify("1", formula).status == "resource_limit_exceeded", formula
    for options in ({}, {"variables": "x,y"}):
        v = Verifier(completion=True, **options)
        text = r"Using the double-angle formula. Thus \boxed{2*sin(x)*cos(x)}"
        assert v.verify("sin(2*x)", text).equivalent is True
        for context in ("Angles in degrees.", "Take x=1.", "If x is even.", "x>0.",
                        "The solution is 1.", "Assume y>0.", "Discard this result."):
            bad = "<think>α</think>\n" + context + "\n" + r"Final answer: \boxed{sin(x)}"
            verdict = v.verify("sin(x)", bad)
            assert verdict.equivalent is None and verdict.side == "actual", bad
            assert verdict.offset is not None and verdict.offset in range(len(bad.encode()))


def test_exact_polynomial_primitives_for_nonlinear_phases():
    v = Verifier(variables="x,y")
    for expected, integrand in [
        ("exp(1)-1", "2*x*exp(x^2)"),
        ("sin(1)/2", "x*cos(x^2)"),
        ("1-cos(1)", "2*x*sin(x^2)"),
        ("exp(y)-1", "y*exp(x*y)"),
        ("sin(y^2)", "2*x*y^2*cos(x^2*y^2)"),
        ("exp(y)*cos(y)-1", "2*x*y*exp(x^2*y)*(cos(x^2*y)-sin(x^2*y))"),
        ("exp(1+y)", "(1+2*x^2)*exp(x^2+y)"),
        ("cos(1+y)", "cos(x^3+y)-3*x^3*sin(x^3+y)"),
    ]:
        ans = f"integrate({integrand},x,0,1)"
        assert v.verify(expected, ans).equivalent is True, integrand
        assert v.verify(expected + "+y", ans).equivalent is False, integrand
        assert v.verify(f"-({expected})", f"integrate({integrand},x,1,0)").equivalent is True

    # Leading powers need not be ordered by the integration variable.
    for order in ("x,y", "y,x"):
        grader = Verifier(variables=order)
        primitive = "(x*y^2+x^2)*exp(x^2*y+y^3)*sin(x*y)"
        actual = f"integrate(diff({primitive},y),y,-1,1)"
        expected = "(x+x^2)*sin(x)*(exp(x^2+1)+exp(-x^2-1))"
        assert grader.verify(expected, actual).equivalent is True
        assert grader.verify(expected + "+x", actual).equivalent is False


def test_incomplete_antiderivatives_never_survive_a_remainder():
    v = Verifier(variables="x,y")
    for integrand in ("exp(x^2)", "exp(x*y)", "sin(x*y)", "(2*x+1)*exp(x^2)",
                      "(2*x*y+1)*exp(x^2*y)", "exp(x^2)*(1+x^2)",
                      "sin(x^2)+2*x*cos(x^2)", "x*cos(x^2+y)+exp(x^3)"):
        assert v.verify("exp(1)-1", f"integrate({integrand},x,0,1)").equivalent is None
    assert v.verify("0", "integrate(sin(x^2),x,1/3,1/3)").equivalent is True
    assert v.verify("0", "integrate(sin(x/x),x,1/3,1/3)").equivalent is None


def test_local_expansions_preserve_the_phase_at_the_center():
    v = Verifier(variables="x,y")
    for expected, formula in [
        ("exp(1)*x", "taylor(exp(x),x,1,1)"),
        ("-1/6", "coeff(sin(x),x,0,3)"),
        ("0", "coeff(exp(x+1)-exp(2*x+1),x,0,0)"),
        ("-exp(1)", "coeff(exp(x+1)-exp(2*x+1),x,0,1)"),
        ("sin(1)", "limit(sin(x),x,1)"),
        ("exp(y)*cos(y)", "limit(exp(y+x)*cos(y-x),x,0)"),
        ("x^3/6", "coeff(exp(x*y),y,0,3)"),
        ("y^2+2*y*x+x^2", "taylor((y+x)^2,x,-3/2,2)"),
        ("exp(y/2)*(y-1)", "coeff(exp(x*y)-exp(y/2+x-1/2),x,1/2,1)"),
        ("(y-1)*cos(y)", "coeff(sin(x*y+y)-sin(x+y),x,0,1)"),
        ("y*exp(y)*(sin(y)+2*cos(y))", "coeff(y*exp(y+x)*sin(2*x+y),x,0,1)"),
        ("1-(x-1)^4/2", "taylor(cos((x-1)^2),x,1,4)"),
        ("1/24", "coeff(taylor(exp(x),x,0,4),x,0,4)"),
        ("taylor(exp(x),x,0,3)", "diff(taylor(exp(x),x,0,4),x)"),
        ("exp(1)-1", "taylor(integrate(exp(x),x,0,1),x,0,3)"),
    ]:
        key = v.prepare(expected)
        assert key.verify(formula).equivalent is True, formula
        assert key.verify(f"({formula})+1/101").equivalent is False, formula
    assert Verifier().verify("1", "limit(exp(x),x,0)").equivalent is True
    assert Verifier().verify("sin(30)", "coeff(sin(x),x,30,0)").equivalent is None
    assert v.verify("1/2", "coeff(sin(x),x,30,0)").equivalent is False


def test_series_cannot_erase_holes_or_qualifications():
    v = Verifier(variables="x,y")
    for formula in [
        "limit(sin(x)/sin(x),x,0)", "taylor((x/x)*exp(y),x,0,0)",
        "coeff(exp(x/x),x,0,0)", "taylor((y/y)*sin(x),x,0,1)",
        "coeff(0*(1/sin(x)),x,0,0)", "taylor(exp(x),x,1/0,2)",
        "taylor(exp(x*y),x,y,1)", "taylor(exp(x),z,0,0)",
        "limit(sin(x),x,inf)", "taylor(exp(sin(x)),x,0,3)",
        "coeff(sin(x),x,0,2/2)", "taylor(sin(x),x,0,-1)",
    ]:
        assert v.verify("1", formula).equivalent is None, formula
    v = Verifier(variables="x,y", completion=True)
    for prior in ["Only for x>0.", "Angles are in degrees.", "Assume y=1."]:
        assert v.verify("1", prior + "\nFinal answer: coeff(sin(x),x,0,1)").equivalent is None


def test_partial_series_limits_and_sparse_orders():
    v = Verifier(variables="x,y", degree=10)
    assert v.verify("y^10/3628800", "coeff(exp(x*y),x,0,10)").equivalent is True
    assert v.verify("0", "taylor(exp(x*y),x,0,10)").status == "resource_limit_exceeded"
    v = Verifier(variables="x", degree=128)
    for n in (0, 1, 2, 4, 11, 16, 32, 64, 128):
        expected = f"1/{factorial(n // 2)}" if n % 2 == 0 else "0"
        assert v.verify(expected, f"coeff(exp(x^2),x,0,{n})").equivalent is True
    for opts, actual in [
        ({"degree": 128}, "coeff(exp(x),x,0,129)"),
        ({"degree": 4}, "taylor(exp(x),x,0,5)"),
        ({"bits": 8}, "coeff(exp(x),x,0,10)"),
        ({"work": 100}, "taylor(exp(x),x,0,8)"),
        ({"tokens": 5}, "limit(sin(x),x,0)"),
        ({"depth": 0}, "coeff(exp(x),x,0,0)"),
    ]:
        verdict = Verifier(variables="x", **opts).verify("0", actual)
        assert verdict.status == "resource_limit_exceeded", actual
    # Cumulative growth of the coefficient vectors is bounded even when
    # the largest individual polynomial still fits the per-polynomial cap.
    v = Verifier(variables="x,y,z,a,b", degree=128, work=4000000)
    result = v.verify("0", "coeff(exp(x*(y+z+a+b)),x,0,16)")
    assert result.status == "resource_limit_exceeded"
    assert "storage" in result.message
