from fractions import Fraction

from hypothesis import given, strategies as st
from verimath import Verifier, verify


def test_literal_exponents_respect_group_depth():
    assert Verifier(depth=0).verify("4", "2^2").equivalent is True
    for expected, body, required in [
        ("4", "2^(2)", 1), ("4", "2^{2}", 1), ("2", "4^{1/2}", 1),
        ("2", r"4^{\frac{1}{2}}", 2), ("2", "(4^{1/2})", 2),
    ]:
        assert Verifier(depth=required).verify(expected, body).equivalent is True
        limited = Verifier(depth=required-1).verify(expected, body)
        assert (limited.status, limited.side) == ("resource_limit_exceeded", "actual")
        assert limited.offset is not None


@given(st.integers(1, 19), st.integers(1, 17), st.integers(1, 14), st.booleans())
def test_negative_powers_against_exact_fractions(numerator, denominator, power, negative_base):
    base = Fraction(-numerator if negative_base else numerator, denominator)
    actual = f"({base})^{{-{power}}}"
    value = base ** -power
    assert verify(str(value), actual).equivalent is True
    assert verify(str(value + Fraction(1, 10_000)), actual).equivalent is False


def test_reciprocals_use_the_existing_domain_and_bit_limits():
    cases = [
        ("-.25", "-2^-2"), (".25", "(-2)^(−2)"), ("-8", "(-2)^{+3}"),
        ("8.15/10000000", r"8.15\times10^{-7}"),
        ("1", "(x-x)^(-0)"), ("1/4", "(x-x+2)^-2"),
        ("3-2*sqrt(2)", "(1+sqrt(2))^-2"), ("1/pi^3", "π^(-3)"),
        ("sqrt(2)/2", "2^(-1/2)"),
    ]
    grader = Verifier(workers=2)
    assert all(r.equivalent is True for r in grader.verify_batch(cases))
    for base in ("0", "(x-x)", "(sqrt(2)-sqrt(2))"):
        assert verify("1", base + "^-1").status == "inconclusive"
    for base in ("x", "(x^2+1)"):
        inverse = base + "^-1"
        assert verify("1/" + base, inverse).equivalent is True
        assert verify("1", inverse).status == "inconclusive"
        assert verify(inverse, "1").status == "inconclusive"
    assert verify("1", "(pi+1)^-1").status == "unsupported_expression"
    assert verify("1", "2^(-1/2)").equivalent is False
    for expr in ("2^(-1/5)", "2^{1+2}", "(-2)^(-x)"):
        assert verify("1", expr).status == "unsupported_expression"
    # The positive-base expression agrees with one only at x=0.
    assert verify("(1/2)^x", "2^(-x)").status == "equivalent"
    assert verify("1", "2^(-x)").status == "inconclusive"
    assert Verifier(variables="x").verify("1", "2^(-x)").status == "not_equivalent"
    for expr in ("2^(-2", "2^{-2)", "2^--2", "2^-3^2"):
        assert verify("1", expr).equivalent is None
    assert verify("0", "1^-4294967296").status == "resource_limit_exceeded"
    limited = Verifier(bits=8)
    assert limited.verify("0", "2^-8").status == "resource_limit_exceeded"
    assert limited.verify("1/128", "2^-7").equivalent is True


def test_declared_quantity_and_utf8_error_position():
    key = Verifier(unit="m", require_unit=True).prepare(".000005")
    assert key.verify("5 × 10^(−3) mm").equivalent is True
    assert key.verify("5 × 10^(−2) mm").equivalent is False
    assert key.verify(r"+5\times10^{-6}\,\mathrm{m}").equivalent is True
    assert key.verify("5 × 10^-3 s").equivalent is False
    for ambiguous in ("5 × 10^-3 + 1 mm", "5 × 10^-3 / 2 mm", "5 mm × 10^-3 mm"):
        assert key.verify(ambiguous).equivalent is None
    text = "数学\nFinal answer: (2-2)^{-1}"
    bad = Verifier(completion=True).verify("1", text)
    assert (bad.status, bad.side, bad.offset) == ("inconclusive", "actual", len(text.split("^")[0].encode()))
