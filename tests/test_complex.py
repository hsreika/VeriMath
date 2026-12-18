"""Check exact complex arithmetic against an independent Gaussian rational field."""
from hypothesis import given, settings, strategies as st
import pytest
import sympy as sp

from verimath import Verifier


def cartesian(z):
    return f"({z.x}+({z.y})*i)"


@settings(max_examples=32, derandomize=True, deadline=None)
@given(st.lists(st.integers(-8, 8), min_size=4, max_size=4), st.integers(1, 8))
def test_gaussian_rational_arithmetic(coords, denominator):
    a, b, c, d = (sp.QQ(n, denominator) for n in coords)
    z, w = sp.QQ_I(a, b), sp.QQ_I(c, d)
    x, y = cartesian(z), cartesian(w)
    v = Verifier(answer_type="complex")
    cases = [(f"{x}+{y}", z+w), (f"{x}-{y}", z-w), (f"{x}*{y}", z*w),
             (f"conj({x})", sp.QQ_I(a, -b)), (f"{x}^4", z**4)]
    if w:
        cases.append((f"{x}/{y}", z/w))
    for text, reference in cases:
        assert v.verify(text, cartesian(reference)).equivalent is True
        assert v.verify(text, cartesian(reference + sp.QQ_I(0, 1))).equivalent is False
    # The principal square root has positive real part, or nonnegative
    # imaginary part on the imaginary axis.
    principal = z if a > 0 or (a == 0 and b >= 0) else -z
    assert v.verify(f"sqrt({x}^2)", cartesian(principal)).equivalent is True


@settings(max_examples=32, derandomize=True, deadline=None)
@given(st.integers(1, 99), st.integers(1, 99), st.sampled_from("+-"))
def test_two_term_i_identity_without_choosing_the_domain(a, b, sign):
    key = f"-{a}{sign}{b}i"
    other = f"{sign}{b}*i-{a}"
    assert Verifier().verify(key, other).equivalent is True
    for v in (Verifier(variable="i"), Verifier(answer_type="complex")):
        assert v.verify(key, other).equivalent is True
    assert Verifier().verify(key, other+"+1").equivalent is None
    assert Verifier().verify(key, f"-{a+1}{sign}{b}i").equivalent is None


def test_cartesian_literal_requires_an_unconditional_complete_answer():
    v = Verifier(completion=True)
    key = v.prepare("3-2i")
    line = r"Thus, the complex number \(z\) is \(\boxed{-2i+3}\)."
    assert key.verify("The imaginary part equals -2.\n" + line).equivalent is True
    for lead in ["Part II:\n", "If z is real.\n", "The conjugate of z is 3+2i.\n",
                 "Answer: 3+i\n", "I am unsure.\n", "3+2i.\n", "I retract this.\n"]:
        assert key.verify(lead + line).equivalent is None
    for candidate in ["i", "2i", "3-2j", "3+2i", "3-2i+i^2+1", "3-2i if i > 0"]:
        assert key.verify(candidate).equivalent is None
    assert Verifier(tokens=3).verify("3-2i", "3-2i").status == "resource_limit_exceeded"


def test_complex_domain_limits_and_diagnostics():
    key = Verifier(answer_type="complex").prepare("i")
    assert key.compare(Verifier(variable="i").prepare("i")).equivalent is None
    assert Verifier(variable="i").verify("i^2", "-1").equivalent is False
    assert Verifier().verify("-1", "i^2").equivalent is None
    with pytest.raises(ValueError):
        Verifier(answer_type="complex", variable="i")
    for options, value in [({"bits": 4}, "(3+2i)^9"), ({"work": 60}, "(2+i)^60"),
                           ({"depth": 2}, "conj(conj(conj(i)))")]:
        v = Verifier(answer_type="complex", **options)
        result = v.verify("i", value)
        assert result.status == "resource_limit_exceeded" and result.side == "actual"
        assert v.verify("i", "i").equivalent is True
    result = Verifier(answer_type="complex").verify("i", "ⅈ + ?")
    assert result.equivalent is None and result.offset == 6
