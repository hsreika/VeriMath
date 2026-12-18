from fractions import Fraction

from hypothesis import given, settings, strategies as st

from verimath import Verifier


@settings(max_examples=40, derandomize=True, deadline=None)
@given(st.integers(-9, 9), st.integers(2, 7), st.integers(1, 8))
def test_named_sequences_preserve_the_rule_and_the_index(shift, base, scale):
    v = Verifier()
    rule = v.prepare(f"a_n=(n{shift:+})^2")
    expanded = f"n^2{2*shift:+}n+{shift**2}"
    assert rule.verify("a_{n}=" + expanded).equivalent is True
    assert rule.verify("a_n=" + expanded + "+1").equivalent is False
    assert rule.verify("b_n=" + expanded).equivalent is None
    assert rule.verify("a_n=" + expanded + "+n").equivalent is None
    geo = v.prepare(f"u_n={scale*base}*{base}^(n-1)")
    assert geo.verify(rf"u_{{n}}={scale}\cdot {base}^n").equivalent is True
    assert geo.verify(rf"v_n={scale}\cdot {base}^n").equivalent is None
    assert geo.verify(f"u_n={scale}*{base}^(n+1)").equivalent is None


def test_sequence_submission_never_inherits_the_key_subject():
    v = Verifier(completion=True)
    key = "S_n=n(n+1)/2"
    final = r"The formula for \(S_n\) is \(\boxed{\frac{n^2+n}{2}}\)."
    assert v.verify(key, final).equivalent is True
    assert v.verify(key, final.replace("S_n", "a_n")).equivalent is None
    assert v.verify(key, r"\boxed{\frac{n^2+n}{2}}").equivalent is None
    assert v.verify(key, r"The formula for \(a_n\) is \boxed{S_n=n(n+1)/2}.").equivalent is None
    for lead in ["S_n=n.", "If n is even.", "n=4.", "n is fixed.", "Part II.",
                 "I retract this.", "The solution is 5.", "1. First.", "For n>0."]:
        assert v.verify(key, lead + "\n" + final).equivalent is None, lead
    for bad in ["a_{n+1}=n+1", "a_n=a_{n-1}+1", "a_n=1/n", "a_n=n^0",
                "a_n=2^n, n>0", "a_n=(-2)^n", "a_n=n^2/n", "i_n=n", "a_n=n\n(n+1)"]:
        assert v.verify(bad, bad).equivalent is None, bad
    for limits, value in [(dict(tokens=4), "a_n=n"), (dict(depth=0), "a_{n}=n"),
                          (dict(degree=1), "a_n=n^2"), (dict(bits=8), "a_n=2^(n+12)"),
                          (dict(tokens=6), "a_n=2^n"), (dict(work=2), "a_n=n")]:
        assert Verifier(**limits).verify(value, value).status == "resource_limit_exceeded"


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


@settings(max_examples=70, derandomize=True, deadline=None)
@given(st.integers(2, 17), st.integers(-8, 8), st.integers(-100, 100))
def test_shifted_indexed_powers_require_the_same_coefficients(base, shift, offset):
    scale = Fraction(base) ** shift
    factor = f"*{scale.numerator}" if shift >= 0 else f"/{scale.denominator}"
    expected = f"{base}^{{n{shift:+}}}{offset:+}"
    prepared = Verifier().prepare(expected)
    assert prepared.verify(f"{base}^n{factor}{offset:+}").equivalent is True
    assert prepared.verify(f"{base}^(n{shift:+}){offset:+}").equivalent is True
    assert prepared.verify(f"{base}^n{factor}{offset+1:+}").equivalent is None
    assert prepared.verify(f"{base+1}^n{factor}{offset:+}").equivalent is None


def test_indexed_power_scope_and_limits():
    v = Verifier()
    assert v.verify("2^n-1", "2^{n-1}").equivalent is None
    for bad in ["0^n", "1^n", "(-2)^n", "2^n/0", "2^n*0", "2^n/2n", "2^n^2",
                "2^{n/2}", "2^n+1/2", "2^{n-1", "2^{n-1)}", "2^\nn"]:
        assert v.verify(bad, bad).equivalent is None, bad
    for limits, text in [({"tokens": 4}, "2^{n+1}"), ({"bits": 8}, "2^{n-16}"),
                         ({"work": 24}, "2^{n+256}"), ({"bits": 8}, "2^n+2048")]:
        result = Verifier(**limits).verify("2^n", text)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual")
    line = r"Thus, the number of subsets is \(\boxed{2^{n-1}}\)."
    key = Verifier(completion=True).prepare("2^n/2")
    assert key.verify(line).equivalent is True
    for prior in ["n=4.", "If n is odd.", "Part II.", "Answer: 2^n.", "I retract this."]:
        assert key.verify(prior + "\n" + line).equivalent is None
    assert key.verify(line + " if n is odd.").equivalent is None
