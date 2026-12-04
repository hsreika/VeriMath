"""Short deterministic property checks for the positive-rational log fragment."""
from fractions import Fraction

from hypothesis import given, settings, strategies as st
from verimath import Verifier


@settings(max_examples=24, derandomize=True, deadline=None)
@given(st.integers(2, 24), st.integers(2, 24), st.integers(-4, 4))
def test_logarithms_reduce_like_positive_rational_products(a, b, n):
    grade = Verifier()
    argument = Fraction(a) ** n / b
    key = grade.prepare(f"ln({argument})")
    assert key.verify(f"{n}*ln({a})-ln({b})").equivalent is True
    assert key.verify(f"{n}*ln({a})-ln({b+1})").equivalent is False
    assert grade.verify(str(n), f"log_{{{a}}}({Fraction(a) ** n})").equivalent is True


def test_logarithm_limits_and_offsets():
    for limits, text in [({}, "ln(4294967297)"), ({"work": 60}, "ln(65521)"),
                         ({"depth": 2}, "ln(ln(ln(2)))")]:
        grade = Verifier(**limits)
        result = grade.verify("1", text)
        assert result.status == "resource_limit_exceeded" and result.side == "actual"
        assert grade.verify("1", "1").equivalent is True
    assert Verifier().verify("1", "ln 2/3").offset == 4
