from fractions import Fraction

from hypothesis import given, strategies as st

from verimath import Verifier


@given(st.integers(-12, 12), st.integers(-12, 12), st.integers(-12, 12))
def test_factored_products_against_independent_coefficients(a, b, c):
    grader = Verifier(variable="t")
    expanded = f"{a}t^2+{a*(b+c)}t+{a*b*c}"
    product = f"{a}(t+{b})(t+{c})"
    assert grader.verify(expanded, product).equivalent is True
    assert grader.verify(expanded + "+1", product).equivalent is False
    # Factor signs and powers bind before the implicit multiplication.
    assert grader.verify(f"-({expanded})^2", f"-({product})({product})").equivalent is True


def test_factored_predicates_and_completion_source_locations():
    v = Verifier(variable="m", completion=True)
    assert v.verify("m>=3", r"Final answer: \boxed{2(m-1)>=4}").equivalent is True
    result = v.verify("m>3", r"Final answer: \boxed{2(m-1)>=4}")
    assert result.equivalent is False
    assert v.verify("0", "2(m-m)").equivalent is True
    assert v.verify("m^2-1", "(m+1) \t (m-1)").equivalent is True
    assert v.verify("m^2-1", "(m+1)\n(m-1)").equivalent is None
    actual = "数学\nFinal answer: 2.0(3)"
    result = v.verify("6", actual)
    assert result.equivalent is None and result.side == "actual"
    assert result.offset == len(actual[:actual.index("(")].encode())


def test_ambiguous_grouped_notation_and_resource_recovery():
    v = Verifier(degree=4)
    for actual in ("1/2(x+1)", "1/(2(x+1))", "x(x+1)", "2^3(x+1)", "0.1(6)",
                   "2(1/2)", "(1)(3)", "x*2(3)", "(x+1)(1,2)", "2(x+y)"):
        assert v.verify("0", actual).equivalent is None, actual
    assert v.verify("0", "(x+1)^3(x-1)^2").status == "resource_limit_exceeded"
    for x in (Fraction(1, 3), Fraction(-2, 5)):
        # Explicit numeric notation still works in the same verifier after a limit.
        assert v.verify(str((x + 1)*(x - 1)), f"({x}+1)*({x}-1)").equivalent is True
