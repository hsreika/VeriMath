import pytest
from hypothesis import given, strategies as st

from verimath import Verifier


@given(st.sampled_from(["x", "n", "i"]), st.integers(-9, 9), st.integers(-9, 9))
def test_compact_binomial_expansion(variable, a, b):
    key = Verifier(variable=variable).prepare(f"({a}*{variable}+{b})^2")
    expanded = f"{a*a}{variable}^2+{2*a*b} {variable}+{b*b}"
    assert key.verify(expanded).equivalent is True
    assert key.verify(expanded + "+1").equivalent is False


def test_coefficients_in_predicates_and_source_diagnostics():
    grader = Verifier(variable="t", completion=True)
    assert grader.verify("-4 <= t <= 4", r"Thus \boxed{.5 t^2 <= 8}.").equivalent is None
    assert grader.verify("-4 <= t <= 4", r"Thus \boxed{|.5 t| <= 2}.").equivalent is True
    assert grader.verify("-2*t^2", "-2t^{2}").equivalent is True
    assert grader.verify("1/2*t", "0.5t").equivalent is True
    result = grader.verify("0.5t", "1/2t")
    assert (result.status, result.side, result.offset) == ("unsupported_expression", "actual", 3)


@pytest.mark.parametrize("answer", ["x(x+1)", "2^3x", "2xy", "2y", "1/(2x)", "1/2x"])
def test_ambiguous_products_and_variable_divisors_stay_ungraded(answer):
    assert Verifier().verify("1", answer).equivalent is None


def test_scientific_spelling_with_declared_e_stays_ungraded():
    grader = Verifier(variable="e")
    assert grader.verify("2*e-3", "2e-3").equivalent is None
    assert grader.verify("2*e-3", "e+e-3").equivalent is True
