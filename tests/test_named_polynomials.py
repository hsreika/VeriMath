from hypothesis import given, settings, strategies as st

from verimath import Verifier


@settings(max_examples=80, derandomize=True, deadline=None)
@given(st.integers(-16, 16), st.integers(-16, 16), st.integers(1, 9))
def test_split_integer_polynomials(a, b, content):
    key = f"{content}n^2{content * (a + b):+}n{content * a * b:+}"
    factors = f"{content}(n{a:+})(n{b:+})"
    wrong_product = f"{content}(n{a + 1:+})(n{b:+})"
    verifier = Verifier(answer_type="linear_factorization", variable="n")
    expected = [True, False, None]
    assert [r.equivalent for r in verifier.verify_batch(
        [(key, actual) for actual in (factors, wrong_product, key)]
    )] == expected
    assert Verifier().verify(key, factors).equivalent is True
    assert Verifier().verify(key, wrong_product).equivalent is None


def test_prepared_keys_preserve_the_submitted_form_and_source_offsets():
    verifier = Verifier(answer_type="linear_factorization", completion=True)
    expanded = verifier.prepare("x^2-1")
    factors = verifier.prepare("(x-1)(x+1)")
    assert expanded.compare(factors).equivalent is True
    assert factors.compare(expanded).equivalent is None
    actual = "π is finite.\nFinal answer: " + r"\boxed{x^2-1}."
    result = expanded.verify(actual)
    assert result.equivalent is None and result.side == "actual"
    assert result.offset is not None
    assert actual.encode()[result.offset:result.offset + 1] == b"-"


def test_factorization_rubric_limits_and_invalid_keys():
    options = dict(answer_type="linear_factorization")
    for limit in (dict(tokens=5), dict(degree=3), dict(bits=12), dict(work=5)):
        result = Verifier(**options, **limit).verify("x^2-1", "(x+10000)^10")
        assert result.status == "resource_limit_exceeded"
    for key in ("1", "x+1", "x^2/2", "(x^2-1)/(x-1)"):
        result = Verifier(**options).verify(key, "(x+1)^2")
        assert result.equivalent is None and result.side == "expected"


def test_implicit_symbols_keep_units_and_partial_functions_separate():
    verifier = Verifier()
    for key, actual in (("m^2", "(m+1)^2-2m-1"), ("n^2", "n^3/n"),
                        ("n^2+n", "n(n+1)"), ("i^2", "-1")):
        assert verifier.verify(key, actual).equivalent is None
