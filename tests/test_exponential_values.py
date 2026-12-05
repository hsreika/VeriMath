from fractions import Fraction

from hypothesis import given, settings, strategies as st

from verimath import Verifier


@settings(max_examples=56, derandomize=True, deadline=None)
@given(st.integers(-9, 9), st.integers(-9, 9), st.integers(1, 31))
def test_integer_exponential_law_and_rational_perturbation(m, n, denominator):
    key = Verifier().prepare(f"exp({m+n})")
    actual = f"exp({m})*exp({n})"
    assert key.verify(actual).equivalent is True
    assert key.verify(f"{actual}+1/{denominator}").equivalent is False


@settings(max_examples=42, derandomize=True, deadline=None)
@given(st.integers(-9, 9), st.integers(1, 9))
def test_cancellation_at_the_explicit_constant(a, b):
    g = Verifier()
    assert g.verify(f"ⅇ+({a})", f"((ⅇ+({a}))*(ⅇ-{b}))/(ⅇ-{b})").equivalent is True
    assert g.verify(str(Fraction(a,b)), f"(({a})*exp(1))/({b}*exp(1))").equivalent is True
    assert g.verify(f"e+({a})", f"((e+({a}))*(e-{b}))/(e-{b})").equivalent is None


def test_exponential_limits_and_utf8_spans():
    for options in (dict(tokens=3), dict(work=8), dict(degree=3)):
        assert Verifier(**options).verify("1","exp(987654321)").status == "resource_limit_exceeded"
    assert Verifier(bits=16).verify("1","123456789*ⅇ").status == "resource_limit_exceeded"
    text = "π is finite.\nFinal answer: 0.\nFinal answer: " + r"\boxed{e^2}."
    verdict = Verifier(completion=True).verify("e^2", text)
    assert verdict.equivalent is None and verdict.side == "actual"
    assert verdict.offset == text.encode().rindex(br"\boxed")
