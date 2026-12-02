from hypothesis import given, strategies as st

from verimath import Verifier


@given(st.integers(-12, 12), st.integers(-12, 12), st.integers(-12, 12))
def test_sized_polynomial_groups_against_expanded_coefficients(a, b, c):
    v = Verifier(variable="t")
    expanded = f"{a}t^2+{a * (b + c)}t+{a * b * c}"
    for product in (
        rf"{a}\left(t+{b}\right)(t+{c})",
        rf"{a}(t+{b}) \left (t+{c}\right )",
        rf"{a}*\left(\left(t+{b}\right)\left(t+{c}\right)\right)",
    ):
        assert v.prepare(expanded).verify(product).equivalent is True
        assert v.verify(expanded + "+1", product).equivalent is False


def test_sized_groups_preserve_precedence_domains_and_collection_rubrics():
    v = Verifier()
    assert v.verify("-169/4", r"-\left(\frac{13}{2}\right)^2").equivalent is True
    assert v.verify(r"\pi", r"\left(2-1\right)\pi").equivalent is True
    assert v.verify("0", r"0*\left(1/0\right)").equivalent is None
    assert v.verify("x>1", r"\left(x-1\right)>0").equivalent is True
    assert v.verify("1", r"\left(1,2\right)").equivalent is None
    pairs = Verifier(answer_type="tuple")
    assert pairs.verify("(3,4)", r"\left(\left(1+2\right),4\right)").equivalent is True
    intervals = Verifier(answer_type="interval")
    assert intervals.verify("(3,4]", r"\left(\left(1+2\right),4\right]").equivalent is True


def test_sized_groups_require_matching_delimiters_and_preserve_ambiguity():
    v = Verifier(completion=True)
    prefix = "数学\nFinal answer: "
    for invalid, at in (
        (r"\left(2)", ")"), (r"(2\right)", "\\right"), (r"\left(2\right]", "]"),
        (r"\left((2\right))", "\\right"), (r"(\left(2)\right)", ")"),
    ):
        result = v.verify("2", prefix + invalid)
        assert result.status == "parse_failure" and result.side == "actual"
        assert result.offset == len((prefix + invalid[:invalid.index(at)]).encode())
    for ambiguous in (r"0.1\left(6\right)", r"1/2\left(x+1\right)", r"x\left(x+1\right)",
                      "(x+1)\n" + r"\left(x-1\right)"):
        assert v.verify("0", ambiguous).status == "unsupported_expression"
    for limited in (Verifier(depth=1), Verifier(tokens=6)):
        assert limited.verify("2", r"\left(\left(2\right)\right)").status == "resource_limit_exceeded"
        assert limited.verify("2", "2").equivalent is True
