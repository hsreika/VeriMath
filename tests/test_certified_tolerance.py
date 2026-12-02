from fractions import Fraction
from math import isqrt

from hypothesis import given, settings, strategies as st
from verimath import Verifier
from verimath.trl import make_reward_from_columns


def test_geometry_and_radius_after_conversion():
    expression = "4-2sqrt(3)-pi/6"
    for tol, expected in ((".00005", True), (".0000001", False)):
        v = Verifier(abs_tol=tol)
        assert v.verify(".0123", expression).equivalent is expected
        assert v.prepare(expression).compare(v.prepare(".0123")).equivalent is expected
    v = Verifier(unit="cm", abs_tol=".01", require_unit=True)
    assert [x.equivalent for x in v.verify_batch([
        ("314.16", "pi m"), ("314.18", "pi m"), ("314.16", "pi kg"), ("314.16", "314.159")])
    ] == [True, False, False, None]
    assert Verifier(unit="cm").verify("100π", "pi m").equivalent is True
    assert make_reward_from_columns()([expression, expression], [".0123"]*2,
                                      abs_tol=[".00005", ".0000001"]) == [1., 0.]


def test_exact_endpoint_cancellation_and_precision_exhaustion():
    v = Verifier(abs_tol="1")
    for sig in ("+1", "-1"):
        assert v.verify("sqrt(2)+pi", f"pi+sqrt(2){sig}").equivalent is True
        assert v.verify("sqrt(2)+pi", f"pi+sqrt(2){sig}*1.00000000001").equivalent is False
    assert Verifier(abs_tol="0").verify("1/pi", "pi/pi^2").equivalent is True
    low = Verifier(abs_tol="1", bits=8)
    limited = low.verify("29/70", "sqrt(2)")
    assert (limited.status, limited.side) == ("resource_limit_exceeded", "comparison")
    assert low.prepare("29/70").compare(low.prepare("sqrt(2)")).status == limited.status
    assert low.verify("1", "sqrt(2)").equivalent is True
    assert v.verify("29/70", "sqrt(2)").equivalent is True


@settings(max_examples=128, derandomize=True, deadline=None)
@given(st.integers(2, 10000), st.integers(1, 9), st.integers(3, 80))
def test_radical_near_a_decimal_boundary_by_integer_squaring(d, coefficient, places):
    scale = 10**places
    n = isqrt(d * coefficient**2 * scale**2)
    v = Verifier(abs_tol="1")
    root = f"{coefficient}*sqrt({d})"
    for numerator in (n, n + 1):
        threshold = Fraction(numerator, scale)
        center = threshold - 1
        # Both endpoints of interest are nonnegative. Squaring is exact here.
        within = coefficient**2*d*threshold.denominator**2 <= threshold.numerator**2
        assert v.verify(str(center), root).equivalent is within
        assert v.verify(f"-({center})", f"-({root})").equivalent is within


def test_pi_refinement_signed_powers_and_extreme_scale():
    # Bracket pi at 50 decimal places to exercise refinement above 128 bits.
    floor = 314159265358979323846264338327950288419716939937510
    scale = 10**50
    v = Verifier(abs_tol="1")
    for power in (-7, -1, 1, 9):
        expr = f"1/pi^{abs(power)}" if power < 0 else f"pi^{power}"
        ends = sorted((Fraction(floor, scale)**power, Fraction(floor + 1, scale)**power))
        # The two endpoints can exceed the default coefficient budget for high powers.
        precise = Verifier(abs_tol="1", bits=4096)
        assert precise.verify(str(ends[0] - 1), expr).equivalent is False
        assert precise.verify(str(ends[1] - 1), expr).equivalent is True
    digits = "31415926535897932384626433832795028841971693993751058209749445923078164062862089986280348253421170679"
    unit = 10**(len(digits) - 1)
    for offset, expected in ((0, False), (1, True)):
        center = Fraction(int(digits) + offset, unit) - 1
        assert v.verify(str(center), "pi").equivalent is expected
    assert v.verify("0", "1/pi^32").equivalent is True
    assert v.verify("0", "pi^32").equivalent is False
