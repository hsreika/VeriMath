from fractions import Fraction
from itertools import permutations
from random import Random

import pytest
from hypothesis import given, settings, strategies as st

from verimath import Verifier


def system(*rows):
    return r"\begin{cases}" + r"\\".join(rows) + r"\end{cases}"


@settings(max_examples=80, derandomize=True, deadline=None)
@given(st.lists(st.integers(-8, 8), min_size=6, max_size=6))
def test_rank_and_rational_solutions(coefficients):
    a, b, c, d, u, v = coefficients
    key = system(f"{a}*x+({b})*y={u}", f"{c}*x+({d})*y={v}")
    grader = Verifier(assignments="x,y")
    det = a*d - b*c
    if not det:
        result = grader.verify(key, "(x,y)=(0,0)")
        assert result.equivalent is None and result.side == "expected"
        return
    x, y = Fraction(d*u - b*v, det), Fraction(a*v - c*u, det)
    assert a*x+b*y == u and c*x+d*y == v
    prepared = grader.prepare(key)
    assert prepared.verify(f"(y,x)=({y},{x})").equivalent is True
    assert prepared.verify(f"x={x},y={y+1}").equivalent is False


def test_overdetermined_rank_swaps_and_prepared_direction():
    grader = Verifier(assignments="x,y,z", workers=2)
    rows = ["y=2", "z=3", "x+y+z=6", "2z+2y+2x=12"]
    solution = grader.prepare("(z,y,x)=(3,2,1)")
    for ordering in permutations(rows):
        key = grader.prepare(system(*ordering))
        assert key.compare(solution).equivalent is True
        assert solution.compare(key).equivalent is None
        repeated = key.compare(key)
        direct = key.verify(system(*ordering))
        assert repeated.equivalent is direct.equivalent is None
        assert (repeated.status, repeated.side, repeated.offset) == (direct.status, "actual", direct.offset)
    result = grader.verify(system(*rows, "x=2"), "(x,y,z)=(1,2,3)")
    assert result.equivalent is None and result.side == "expected"


def test_plain_systems_and_trailing_tex_row_breaks():
    v = Verifier(assignments="x,y")
    for key in ("x + y = 5; x - y = 1", "x=3; y=x-1",
                r"\begin{cases}x+y=5\\x-y=1\\ \end{cases}"):
        assert v.verify(key, "(y,x)=(2,3)").equivalent is True
        assert v.verify(key, key).equivalent is None
    assert v.verify("x=3; y=2", "y=2; x=3").equivalent is True


@pytest.mark.parametrize("fields,record", [
    ("x,y,frac", r"x=\frac{1}{2};y=2;frac=3"),
    ("x,y,boxed", r"x=\boxed{1};y=\boxed{2};boxed=\boxed{3}"),
    ("x,y,cdot", r"x=1\cdot 2;y=2;cdot=3"),
])
def test_legacy_semicolon_records_take_precedence(fields, record):
    verifier = Verifier(assignments=fields)
    assert verifier.verify(record, record).equivalent is True
    assert verifier.verify(record, record + ";x=1").equivalent is None


def test_eight_unknowns_with_extra_equations():
    names = "abcdefgh"
    rng = Random(809)
    solutions = [3, -2, 5, 1, 8, 0, 7, -3]
    # A unit lower-triangular matrix has a unique solution. Shuffle the rows
    # and append linear combinations to test pivoting and consistency.
    matrix = [[rng.randrange(-3, 4) if j < i else int(j == i) for j in range(8)]
              for i in range(8)]
    matrix.extend([[a+b for a, b in zip(matrix[i], matrix[(i+1) % 8], strict=True)]
                   for i in range(8)])
    rng.shuffle(matrix)
    rows = ["+".join(f"({v})*{name}" for name, v in zip(names, row, strict=True))
            + "=" + str(sum(a*b for a, b in zip(row, solutions, strict=True))) for row in matrix]
    verifier = Verifier(assignments=",".join(names), tokens=4096, work=200000)
    actual = ",".join(f"{n}={v}" for n, v in zip(names, solutions, strict=True))
    assert verifier.verify(system(*rows), actual).equivalent is True


@pytest.mark.parametrize("rows", [
    ("x+y=1",), ("x+y=1", "x+y=2"), ("x*y=1", "y=1"), ("x/x=1", "y=1"),
    ("x+y=1", "x+z=2"), ("x=y=1", "y=1"), ("x=2", "y=3, x>0"),
    ("x^0=1", "y=3"), ("x=1", ""), ("x=1", "y=1/0"),
])
def test_incomplete_or_unsupported_system_has_no_key(rows):
    result = Verifier(assignments="x,y").verify(system(*rows), "x=1,y=1")
    assert result.equivalent is None and result.side == "expected"


def test_system_limits_and_original_utf8_offset():
    key = system("α+β=6", "α-β=4")
    assert Verifier(assignments="α,β").verify(key, r"(\beta,\alpha)=(1,5)").equivalent is True
    unsupported = system("α+β=6", "α+γ=4")
    result = Verifier(assignments="α,β").verify(unsupported, "α=5,β=1")
    assert result.side == "expected" and result.offset == unsupported.encode().index("γ".encode())
    for options in (dict(tokens=6), dict(work=15), dict(bits=5)):
        result = Verifier(assignments="x,y", **options).verify(system("15*x+14*y=10", "13*x-12*y=9"),
                                                                "x=1,y=1")
        assert result.status == "resource_limit_exceeded"
    oversized = system(*["x=1"]*17)
    assert Verifier(assignments="x").verify(oversized, "x=1").status == "resource_limit_exceeded"


def test_named_tuple_keeps_an_untyped_or_conflicting_response_in_review():
    v = Verifier(completion=True)
    key = "(x,y)=(3,4)"
    assert v.verify(key, r"The ordered pair \((x,y)\) is \boxed{(3,4)}.").equivalent is True
    for text in [r"The ordered pair \((y,x)\) is \boxed{(3,4)}.", r"\boxed{(3,4)}.",
                 r"The triple \((x,y)\) is \boxed{(3,4)}.",
                 r"The ordered pair \((x,y)\) is \boxed{(x,y)=(3,4)}."]:
        assert v.verify(key, text).equivalent is None
    for previous in [r"The ordered pair \((x,y)\) is \((6,7)\).", "Final answer: 0.",
                     "This applies only if the extra condition holds.", "These are candidate permutations."]:
        result = v.verify(key, previous + "\n" + r"The pair \((x,y)\) is \boxed{(3,4)}.")
        assert result.equivalent is None and result.side == "actual"
