"""Compare exact rectangular products with an independent rational implementation."""
from fractions import Fraction
from random import Random

import pytest

from verimath import Verifier


def render(rows):
    return r"\begin{pmatrix}" + r"\\".join("&".join(map(str, row)) for row in rows) + r"\end{pmatrix}"


def test_ordered_rectangular_products():
    rng = Random(20261205)
    grade = Verifier(answer_type="matrix", cache_size=0)
    for m in range(1, 4):
        for n in range(1, 4):
            for k in range(1, 4):
                def entries(rows, cols):
                    return [[Fraction(rng.randrange(-9, 10), rng.randrange(1, 6))
                             for _ in range(cols)] for _ in range(rows)]
                left, right = entries(m, n), entries(n, k)
                product = [[sum(a*b for a, b in zip(row, col, strict=True))
                            for col in zip(*right)] for row in left]
                expr = render(left) + "*" + render(right)
                assert grade.verify(render(product), expr).equivalent is True
                product[-1][-1] += 1
                assert grade.verify(render(product), expr).equivalent is False


def test_bounds_include_intermediates_and_original_locations():
    unit = render([[1]])
    grade = Verifier(answer_type="matrix")
    full = render([[1]*8]*8)
    assert grade.verify(full, full).equivalent is True
    for candidate in [full+"+"+unit, render([[1]]*9)+"*"+render([[1]*9])]:
        result = grade.verify(unit, candidate)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual")
    for options, candidate in [({"depth": 2}, "((("+unit+")))"),
                               ({"tokens": 4}, render([[1, 2]])),
                               ({"bits": 8}, render([["2^20"]])),
                               ({"work": 100}, full)]:
        result = Verifier(answer_type="matrix", **options).verify(unit, candidate)
        assert result.status == "resource_limit_exceeded"
    submitted = "Résumé.\nFinal answer: " + r"\boxed{" + render([[1, 2], [3]]) + "}"
    result = Verifier(completion=True).verify(unit, submitted)
    assert result.side == "actual"
    assert result.offset == submitted.encode().index(rb"\end")


def test_declared_domain_and_prepared_comparison():
    grade = Verifier(answer_type="matrix")
    row, col = render([[1, 2]]), render([[1], [2]])
    assert grade.prepare(row).compare(grade.prepare(col)).equivalent is False
    auto = Verifier()
    assert auto.prepare(row).compare(auto.prepare(col)).equivalent is None
    assert grade.verify(r"\begin{pmatrix}1&\end{pmatrix}", row).side == "expected"
    for options in [{"variable": "x"}, {"choices": "AB"}, {"unit": "m"}, {"abs_tol": ".01"}]:
        with pytest.raises(ValueError):
            Verifier(answer_type="matrix", **options)
