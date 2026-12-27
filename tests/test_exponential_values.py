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


def test_positive_rational_base_identities_and_binding():
    v = Verifier()
    for key, actual in [
        ("2^(x+1)", "2*2^x"),
        ("2^(x^2+1)", "2*2^(x^2)"),
        ("4^x", "2^(2*x)"),
        ("(2^x)^3", "8^x"),
        ("2^x+2^x", "2*2^x"),
        ("(2/3)^x*(3/5)^x", "(2/5)^x"),
        ("2^(x+1)*3^(x-2)", "(2/9)*6^x"),
        ("2^x/2^x", "1"),
        ("(2^x+3^x)/2^x", "1+(3/2)^x"),
        ("3/2^x", "3*2^(-x)"),
        ("(2^x)^(-1)", "(1/2)^x"),
        ("2^-x", "(1/2)^x"),
        ("2^x*2^{-x}", "1"),
        ("2^x*(x+1)", "x*2^x+2^x"),
        ("(2^x+3^x)^2", "4^x+2*6^x+9^x"),
        ("4^(x+1/2)", "2*4^x"),
        ("(4/9)^(x+1/2)", "(2/3)*(4/9)^x"),
        ("2^(x-1)", "2^x/2"),
        ("2^{x/2}", "4^{x/4}"),
        ("2^(x-x)", "1"),
        ("1^x", "1"),
        ("-2^x", "-(2^x)"),
        ("2^x-2^x", "0"),
        ("(2^x)^0", "1"),
        ("(2^x-2^x)^0", "1"),
        ("(x*2^x)^0", "1"),
        ("(2^x+3^x)^0", "1"),
    ]:
        assert v.verify(key, actual).equivalent is True, (key, actual)
        assert v.verify(actual, key).equivalent is True
        assert v.prepare(key).compare(v.prepare(actual)).equivalent is True
    for key, actual in [
        ("2^x", "3^x"),
        ("2^x+1", "2^(x+1)"),
        ("2/3^x", "(2/3)^x"),
    ]:
        assert v.verify(key, actual).equivalent is None
    # This new fragment does not change numeric powers or the legacy indexed
    # inference for a default-x verifier.
    assert v.verify("2^{1/2}", "sqrt(2)").equivalent is True
    assert v.verify("2^(1+2)", "8").equivalent is None
    assert v.verify("2^n", "4^n").equivalent is None
    assert Verifier(variable="n").verify("4^n", "2^(2*n)").equivalent is True
    assert Verifier(variable="t").verify("4^t", "2^(2*t)").equivalent is True
    theta = Verifier(variable="θ")
    assert theta.verify("4^θ", r"2^{2*\theta}").equivalent is True


@settings(max_examples=30, derandomize=True, deadline=None)
@given(st.sampled_from([(2, 3), (3, 5), (5, 7), (7, 2)]),
       st.integers(1, 3), st.integers(1, 3),
       st.sampled_from([-3, -2, -1, 1, 2, 3]), st.integers(-3, 3), st.integers(-3, 3))
def test_generated_exact_prime_exponent_normalization(primes, m, n, a, b, shift):
    p, q = primes
    base = Fraction(p**m, q**n)
    variable_part = f"({a})*x^2+({b})*y"
    phase = f"({variable_part})+({shift})"
    key = f"({base})^({phase})"
    decomposed = f"{p}^({m}*({phase}))/{q}^({n}*({phase}))"
    scaled = f"({base**shift})*({base})^({variable_part})"
    # At the origin the coefficients are exact rational powers. A companion
    # adding one is genuinely unequal on the declared ring.
    origin = base**shift
    assert origin == Fraction(p)**(m*shift) / Fraction(q)**(n*shift)
    assert origin != origin + 1
    v = Verifier(variables="x,y")
    assert v.verify(key, decomposed).equivalent is True
    assert v.verify(key, scaled).equivalent is True
    assert v.prepare(scaled).compare(v.prepare(decomposed)).equivalent is True
    assert v.verify(key, decomposed+"+1").equivalent is False


def test_declared_positive_base_polynomial_amplitudes_and_mismatches():
    v = Verifier(variables="x,y")
    for key, answer in [
        ("(2/3)^(x+y)", "2^(x+y)/3^(x+y)"),
        ("2^(x+y)", "2^x*2^y"),
        ("(2/3)^(x*y+1)*(3/5)^(x*y+1)", "(2/5)^(x*y+1)"),
        ("x*2^y+y*2^y", "(x+y)*2^y"),
        ("2^x*y-2^x*y", "0"),
        ("(2^x+3^y)/2^x", "1+3^y/2^x"),
        ("(2^x+2^x)^2", "4*4^x"),
        ("2^(x+1/3*x)", "2^(4*x/3)"),
        ("2^((x^2+1)/(x^2+1)+y)", "2*2^y"),
        ("((x^2+1)/(x^2+1)*2)^y", "2^y"),
        ("(x-x+4)^y", "2^(2*y)"),
        ("(x-x+4)^(y-y)", "1"),
    ]:
        assert v.verify(key, answer).equivalent is True, (key, answer)
    for key, answer in [
        ("2^x", "2^y"),
        ("2^x", "3^x"),
        ("2^(x+y)", "2^x+2^y"),
        ("2^(x^2)+2^x", "2^(x^2+1)"),
        ("x*2^y", "2^y+x"),
        ("2^x+1", "2^(x+1)"),
        ("2/(3^x)", "(2/3)^x"),
    ]:
        assert v.verify(key, answer).equivalent is False, (key, answer)
        assert v.prepare(answer).compare(v.prepare(key)).equivalent is False


def test_substitution_normalizes_constant_prime_exponents():
    v = Verifier(variables="x,y")
    for key, expression in [
        ("2*4^y", "subs(4^x,x,y+1/2)"),
        ("7/2", "subs((4/49)^x,x,-1/2)"),
        ("2^(y^2+2*y+1)", "subs(2^(x^2),x,y+1)"),
        ("y*2^x+3^y", "subs(x*2^y+3^x,x,y,y,x)"),
        ("0", "subs(4^x-2^(2*y),x,y)"),
        ("0", "subs(2^x-2*2^y,x,y+1)"),
        ("3^x/2^y", "subs((2^x/3^y)^(-1),x,y,y,x)"),
        ("2^y", "subs(2^x,x,y,y,1)"),
        ("2^x", "subs(2^x,x,(x^3+x)/(x^2+1))"),
    ]:
        assert v.prepare(key).verify(expression).equivalent is True, expression
        assert v.verify(expression, key).equivalent is True, expression
        assert v.verify(expression, f"({key})-1/5").equivalent is False, expression
    # The fractional power of 2 alone would require a nonrational coefficient.
    for actual in [
        "subs(2^x,x,y+1/2)", "subs(2^x,x,x/x)", "subs(1^x,x,0*(1/x))",
        "subs(2^x,x,(x^2-1)/(x-1))", "subs(2^x-2^x,y,1/y)",
        "subs(2^x,x,exp(y))", "subs((-2)^x,x,2)",
    ]:
        assert v.verify("1", actual).equivalent is None, actual
    assert Verifier().verify("2*4^x", "subs(4^x,x,x+1/2)").equivalent is True
    assert Verifier().verify("4^x", "subs(2^x,x,x+1)").equivalent is None


def test_substituted_exponential_shifts_obey_degree_and_bit_limits():
    for limits, rule in [
        (dict(bits=8), "subs(2^x,x,8)"),
        (dict(bits=8), "subs((1/2)^x,x,8)"),
        (dict(degree=5), "subs(2^(x^2),x,y^3)"),
        (dict(degree=5), "subs(x^2*2^x,x,y^3)"),
        (dict(work=7), "subs(2^x,x,2)"),
        ({}, "subs(2^x,x,4294967296)"),
    ]:
        result = Verifier(variables="x,y", **limits).verify("1", rule)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual"), rule


def test_positive_base_unsupported_domains_and_exponent_scope():
    v = Verifier()
    for bad in [
        "(-2)^x", "0^x", "x^x", "e^x", "2^(x+1/2)",
        "2^(x+sqrt(2))", "2^(sin(x))", "2^(x/(x-1))",
        "2^x/0", "(2^x)/(2^x-1)", "(2^x)/(x*2^x)",
        "0*(2^x)/(x*2^x)", "2^x^2", "2^(x)^2", "2^x=2",
        "2^\nx", "2\n^x", "2^(x+y)", "2^(1+x+y)", "exp(x)+2^x",
        "diff(2^x,x)", "integrate(2^x,x,0,1)",
    ]:
        assert v.verify("2^x", bad).equivalent is None, bad
    assert v.verify("2^x", "exp(2*x)").equivalent is None
    assert v.verify("f(x)=2^x", "f(t)=2^t").equivalent is None
    assert Verifier(extraction="gsm8k").verify("1", "#### 2^x/2^x").equivalent is None
    declared = Verifier(variables="x,y")
    assert declared.prepare("2^x").compare(Verifier(variables="x,z").prepare("2^x")).equivalent is None
    for bad in [
        "2^((x^2-1)/(x-1))",
        "0*2^(x/x)",
        "1^(x/x)",
        "2^(x/x+y)",
        "(2^x)*((y^2-1)/(y-1))",
        "2^x/(2^x+2)",
        "(2^x)^y",
        "((x^2-1)/(x-1))^y",
        "(2*x/x)^y",
        "(x/x+1)^(y-y)",
        "((x^2+1)/(x^2+1)*y)^x",
        "((x^2+1)/(x^2+1)-2)^x",
        "((x-x)/(x^2+1))^y",
        "2^-x^2",
        "2^x2",
    ]:
        assert declared.verify("2^x", bad).equivalent is None, bad


def test_power_zero_requires_an_everywhere_defined_operand():
    for v in (Verifier(), Verifier(variables="x")):
        for body in ("(2^x-1)/(2^x-1)", "(x/x)*2^x", "(-2)^x", "0^x",
                     "2^(x/x)", "2^x/0", "1/(2^x-2^x)"):
            text = f"({body})^0"
            assert v.verify("1", text).equivalent is None, text
            assert v.verify(text, "1").equivalent is None, text


def test_positive_base_completion_and_limits():
    v = Verifier(completion=True)
    key = "2^(x+1)"
    last = r"Final answer: \boxed{2*2^x}"
    assert v.verify(key, last).equivalent is True
    assert v.prepare(key).verify(last).equivalent is True
    assert v.verify(key, r"Using the exponential identity. Thus \boxed{2*2^x}").equivalent is True
    for lead in (
        "Let x=1.", "If x>0.", "For x!=0.", r"Answer: \boxed{2^x}.",
        "The other answer is 5.", "Part II.",
    ):
        assert v.verify(key, lead+"\n"+last).equivalent is None, lead
    assert v.verify(key, last + " except at x=3").equivalent is None
    text = "<think>π</think>\n" + r"Final answer: \boxed{2^{x+1/2}}"
    result = v.verify(key, text)
    assert result.equivalent is None and result.side == "actual"
    assert result.offset == text.encode().index(b"^")

    cases = [
        ({"bits": 8}, "2^(x+20)"),
        ({"bits": 8}, "4^(128*x)"),
        ({"degree": 2}, "2^(x^3+1)"),
        ({"degree": 1}, "(x*2^x)^2"),
        ({"tokens": 3}, "2^{x}"),
        ({"depth": 0}, "2^(x)"),
        ({"work": 200}, "1000000007^x"),
        ({}, "4294967296^x"),
        ({}, "+".join(f"2^({i}*x)" for i in range(1, 130))),
        ({}, "*".join(f"{p}^x" for p in (
            2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59,
            61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109, 113, 127, 131, 137,
        ))),
    ]
    for options, actual in cases:
        limited = Verifier(**options)
        result = limited.verify("1", actual)
        assert result.status == "resource_limit_exceeded" and result.side == "actual", (options, actual)
        assert limited.verify("1", "1").equivalent is True
