from fractions import Fraction

import pytest
from hypothesis import given, strategies as st

from examples.bounded_reference import BoundedReference


@given(start=st.integers(-40, 40), width=st.integers(0, 20), offset=st.integers(-25, 45))
def test_endpoint_grades_agree_with_all_possible_reference_values(start, width, offset):
    lower = Fraction(start, 100)
    upper = lower + Fraction(width, 100)
    answer = lower + Fraction(offset, 100)
    tol = Fraction(1, 10)
    distance_to_nearest = max(lower - answer, answer - upper, 0)
    distance_to_farthest = max(abs(answer - lower), abs(answer - upper))
    truth = True if distance_to_farthest <= tol else False if distance_to_nearest > tol else None
    assert BoundedReference(lower, upper, abs_tol=".1").grade(str(answer)) is truth


def test_boundaries_and_incomplete_answers():
    key = BoundedReference(Fraction(-1, 10), Fraction(1, 10), abs_tol=".1", completion=True)
    assert key.grade(r"Final answer: \boxed{0}") is True
    assert key.grade("-0.2") is None
    assert key.grade("0.2") is None
    assert key.grade("0.200001") is False
    assert key.grade("Answer unknown.") is None
    exact = BoundedReference(Fraction(1, 7), Fraction(1, 7), abs_tol="0")
    assert exact.grade("1/7") is True
    assert exact.grade("0.142857") is False
    with pytest.raises(ValueError, match="refine"):
        BoundedReference(Fraction(0), Fraction(1), abs_tol=".1")
    with pytest.raises(ValueError, match="lower"):
        BoundedReference(Fraction(1), Fraction(0), abs_tol="1")
