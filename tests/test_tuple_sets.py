"""Small independent controls for finite sets of ordered coordinate solutions."""
from fractions import Fraction
import random

import pytest

from verimath import Verifier


def render(points):
    return "{" + ",".join(f"({x},{y})" for x, y in points) + "}"


def test_exact_set_equality_against_python():
    rng = random.Random(907)
    grade = Verifier(answer_type="tuple_set", workers=1, cache_size=0)
    for _ in range(12):
        points = [(Fraction(rng.randrange(-9, 10), 3), Fraction(rng.randrange(-9, 10), 2))
                  for _ in range(4)]
        key = grade.prepare(render(points))
        for other in (points[::-1], points + points[:1], points[:-1],
                      [(y, x) for x, y in points], points + [(51, 52)]):
            assert key.verify(render(other)).equivalent is (set(points) == set(other))


def test_member_and_coordinate_budgets_count_duplicates():
    grade = Verifier(answer_type="tuple_set")
    for member, limit in [("()", 64), ("(1,2)", 32)]:
        assert grade.verify(member, ",".join([member] * limit)).equivalent is True
        key = grade.prepare(member)
        over = key.verify(",".join([member] * (limit + 1)))
        assert (over.status, over.side) == ("resource_limit_exceeded", "actual")
        assert key.verify(member).equivalent is True
    for config in [{"tokens": 8}, {"work": 60}, {"depth": 2}]:
        limited = Verifier(answer_type="tuple_set", **config)
        assert limited.verify("{}", "{((((((2))))),3),(1,2)}").status == "resource_limit_exceeded"


def test_question_selects_the_shape_and_reports_bad_references():
    sample = "{(1,2),(3,4)}"
    assert Verifier().verify(sample, sample).equivalent is None
    assert Verifier(answer_type="set").verify(sample, sample).equivalent is None
    grade = Verifier(answer_type="tuple_set")
    assert grade.verify("(,n)", sample).side == "expected"
    for config in [{"variable": "x"}, {"unit": "m"}, {"choices": "AB"}, {"abs_tol": ".1"}]:
        with pytest.raises(ValueError):
            Verifier(answer_type="tuple_set", **config)
