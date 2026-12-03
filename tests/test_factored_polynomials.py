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


@given(st.integers(1, 16), st.integers(1, 16),
       st.fractions(min_value=-5, max_value=5, max_denominator=8),
       st.fractions(min_value=-5, max_value=5, max_denominator=8))
def test_sparse_rational_products(m, n, a, b):
    # Equal exponents can combine or cancel the two middle terms.
    product = f"(x^{m}+({a}))*(x^{n}+({b}))"
    coefficients = {m + n: Fraction(1), 0: a * b}
    for degree, coefficient in ((m, b), (n, a)):
        coefficients[degree] = coefficients.get(degree, 0) + coefficient
    expanded = "+".join(f"({c})*x^{d}" for d, c in coefficients.items() if c)
    grader = Verifier()
    assert grader.verify(expanded, product).equivalent is True
    assert grader.verify(expanded + "+x", product).equivalent is False


def test_zero_coefficients_still_count_toward_the_work_budget():
    # This operand used 150 work units before the zero-coefficient shortcut.
    product = "(x^4+1)*(x^3-1)"
    limited = Verifier(work=149)
    for _ in range(2):
        result = limited.verify("0", product)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual")
        assert limited.verify("x", "1*x").equivalent is True
    assert Verifier(work=150).verify("0", product).equivalent is False
