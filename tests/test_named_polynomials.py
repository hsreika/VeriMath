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


def test_inferred_rings_are_independent_and_only_prove_identities():
    v = Verifier(workers=2)
    for expr, at in [("2x/x+3y=4", 2), (r"\frac{2x}{x}+3y=4", 0)]:
        bad = v.verify("2x+3y=4", expr)
        assert (bad.status, bad.side, bad.offset) == ("unsupported_expression", "actual", at)
    examples = [
        ("(a+b)^2", "a^2+2*a*b+b^2"),
        ("3(x+y)(y+z)(z+x)", "(z+y)*(x+z)*3*(y+x)"),
        (r"\frac{n}{2n+1}", "2*n/(4*n+2)"),
        (r"\frac{1}{a-b}", "-1/(b-a)"),
        ("1/a+1/b", "(b+a)/(b*a)"),
        ("n^2/2", "0.5n^2"),
        (r"\frac{2n+2}{2}", "n+1"),
    ]
    assert all(r.equivalent is True for r in v.verify_batch(examples))
    for key, answer in examples:
        assert v.prepare(answer).compare(v.prepare(key)).equivalent is True
        assert v.verify(key, answer + "+1").equivalent is None
    for key, actual in [
        ("a+b", "b+a"), ("a*b", "p*q"), ("a*b", "a*b+c-c"), ("a*b", "a-b"),
        ("a*b", "ab"), ("a*b", "a(b)"), ("a*b", "a b"),
        ("a/b", "a*b/b^2 + 0/a"), ("1/a", "1/b"),
        ("(a+b)/b", "(a+b)*a/(b*a)"), ("a/b", "a/2b"),
        ("a+i", "i+a"), ("m+n", "n+m"), ("a+b", "a\n+b"),
        ("a^0+b", "b+1"), ("n^2", "n^3/n"),
    ]:
        assert v.verify(key, actual).equivalent is None, (key, actual)


def test_symbolic_completion_rejects_conflicts_and_hidden_restrictions():
    comp = Verifier(completion=True)
    key = comp.prepare("(a+b)^2")
    last = r"Final answer: \boxed{b^2+2*a*b+a^2}"
    assert key.verify(last).equivalent is True
    assert key.verify("<think>ignored</think>\nExpand the square.\n" + last).equivalent is True
    for prior in ["Answer: 4.", "If a>0.", "Let a=1.", "For b positive.",
                  "Suppose b is fixed.", r"\[a=2\]", r"\[\frac{a^2}{a}=a\]",
                  r"\[1/a\]", "Do not submit this.", "Case 1.", "Part 2."]:
        assert key.verify(prior + "\n" + last).equivalent is None, prior
    assert key.verify(last + " except at a=0").equivalent is None
    assert key.verify(last + "\n" + last).equivalent is None
    assert key.verify(r"\[(b+a)^2\]" + "\n" + last).equivalent is True
    assert key.verify(r"\[(a-b)^2\]" + "\n" + last).equivalent is None
    assert key.verify(r"\[3\]" + "\n" + last).equivalent is None
    limited = Verifier(completion=True, tokens=10)
    assert limited.verify("(a+b)^2", "\\[(a+b)^2\\]\nFinal answer: (a+b)^2").status == "resource_limit_exceeded"
    assert key.verify(last.replace("b^2", "b^3")).equivalent is None
    assert comp.verify("a/b", "If b=1.\nFinal answer: a/b").equivalent is None
    assert comp.verify("a/b", "Answer: 3.\nFinal answer: a/b").equivalent is None


def test_fraction_against_independently_inferred_polynomial():
    v = Verifier()
    full = v.prepare("(t^2+1)*(t+1)/(t^2+1)")
    poly = v.prepare("t+1")
    assert poly.compare(full).equivalent is True
    assert full.compare(poly).equivalent is True
    for text in ("t+2", "u+1", "t", "t+1+0/t"):
        assert full.verify(text).equivalent is None
    assert poly.verify("(t^2-1)/(t-1)").equivalent is None


def test_real_exclusions_use_a_common_axis_and_ignore_multiplicity():
    v = Verifier(variables="x,y")
    a = "x+1/y+0/((y^3-2)^2*(y^2+1))"
    b = "x+1/y+0/((y^3-2)*(y^2+2))"
    assert v.verify(a, b).equivalent is True
    assert v.verify(a, b + "+1").equivalent is False
    assert v.verify(a, b.replace("y^3-2", "y^3-3")).equivalent is None
    assert v.verify("1+0/x", "1+0/y").equivalent is None
    assert v.verify("1+0/(x^2-2)", "1+0/(y^2-2)").equivalent is None
    assert v.verify("x/x", "(x^2+1)/(x^2+1)").equivalent is None
    assert v.verify("x/x", "x^3/x^3").equivalent is True
