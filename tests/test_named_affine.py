from hypothesis import given, settings, strategies as st

from verimath import Verifier


@settings(max_examples=48, derandomize=True, deadline=None)
@given(st.sampled_from("aknpq"), st.integers(1, 400), st.integers(-400, 400).filter(bool))
def test_affine_identity_requires_both_coefficients_and_the_same_name(name, slope, intercept):
    key = f"{slope}{name}{intercept:+}"
    prepared = Verifier().prepare(key)
    assert prepared.verify(f"{intercept} + {slope} * {name}").equivalent is True
    assert prepared.verify(f"{intercept} + {slope+1} * {name}").equivalent is None
    other = "k" if name == "n" else "n"
    assert prepared.verify(key.replace(name, other)).equivalent is None


def test_limits_and_original_utf8_span():
    key = "7n+11"
    assert Verifier(tokens=2).verify(key, key).status == "resource_limit_exceeded"
    assert Verifier(bits=16).verify("123456789n+2", key).status == "resource_limit_exceeded"
    text = "π was computed.\nThe simplified expression is " + r"\boxed{7n+11}."
    assert Verifier(completion=True).verify(key, text).equivalent is True
    conflict = "The expression is 7n+12.\n" + text
    result = Verifier(completion=True).verify(key, conflict)
    assert result.side == "actual" and result.offset == conflict.encode().rindex(b"7n+11")


def test_domain_evidence_stays_visible():
    g = Verifier(completion=True)
    for proof in [r"We simplify \(\frac{n^2-1}{n-1}\).", "We divide by a common factor.",
                  "For odd indices.", "Do not use the following result.", "Working modulo 5."]:
        answer = proof + "\nWe collected the terms.\n" + r"The simplified expression is \boxed{1+n}."
        assert g.verify("n+1", answer).equivalent is None
    assert g.verify("e+1", "exp(1)+1").equivalent is None
    assert g.verify("1/2", "n+1").equivalent is None
