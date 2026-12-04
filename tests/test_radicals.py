"""Check exact radical arithmetic against a separately constructed SymPy expression."""
import sympy as sp
from hypothesis import given, settings, strategies as st
from verimath import Verifier, verify


@settings(max_examples=100, deadline=None, derandomize=True)
@given(st.integers(-9, 9), st.integers(1, 9), st.integers(1, 40), st.integers(1, 40),
       st.sampled_from(("+", "-", "*", "/")), st.integers(1, 3))
def test_symbolic_oracle_and_small_perturbation(a, b, m, n, op, exponent):
    left = a + sp.sqrt(m)
    right = b + sp.sqrt(n)  # strictly positive, including when the root is rational
    exact = {"+": left + right, "-": left - right, "*": left * right, "/": left / right}[op]
    canonical = str(sp.expand(sp.radsimp(exact**exponent)))
    expression = f"(({a}+sqrt({m})){op}({b}+sqrt({n})))^{exponent}"
    reference = Verifier().prepare(expression)
    assert reference.verify(canonical).equivalent is True
    assert reference.verify(f"({canonical})+1/100000").equivalent is False


def test_square_classes_and_public_entry_points():
    cases = [
        (r"\sqrt{\frac{18}{25}}", r"\frac{3\sqrt{2}}{5}"),
        (r"\frac{1}{\sqrt{3}-\sqrt{2}}", "sqrt(2)+sqrt(3)"),
        ("sqrt(2)*sqrt(3)*sqrt(6)", "6"),
        ("sqrt(2)*(sqrt(3)+sqrt(5))", "sqrt(6)+sqrt(10)"),
        ("sqrt(0)", "0"),
        ("sqrt(2/3)", "sqrt(6)/3"),
        ("sqrt(2)^2*x", "2*x"),
        ("2sqrt(3)^2", "6"),
        ("1/(2sqrt(3))", "sqrt(3)/6"),
        ("sqrt(2)-sqrt(2)+x", "x"),
    ]
    v = Verifier(workers=2)
    assert all(r.equivalent is True for r in v.verify_batch(cases))
    for a, b in cases:
        assert v.prepare(a).compare(v.prepare(b)).equivalent is True
    assert verify("sqrt(2)", "1.4142135623730951").equivalent is False
    assert verify("sqrt(2)", "-sqrt(2)").equivalent is False
    assert verify("sqrt(2)+sqrt(3)", "sqrt(5)").equivalent is False


@settings(max_examples=70, deadline=None, derandomize=True)
@given(st.integers(-24, 24), st.integers(1, 16), st.integers(0, 64))
def test_braced_fraction_times_a_root(a, b, n):
    expected = sp.Rational(a, b) * sp.sqrt(n)
    actual = rf"\frac{{{a}}}{{{b}}}\sqrt{{{n}}}"
    grade = Verifier().prepare(actual)
    assert grade.verify(str(expected)).equivalent is True
    assert grade.verify(str(expected + sp.Rational(1, 101))).equivalent is False


def test_fraction_root_scope_and_diagnostics():
    assert verify("6", r"-\dfrac{-3}{2} sqrt(16)").equivalent is True
    assert verify("2/3", r"\tfrac{1+1}{3}\sqrt{1}").equivalent is True
    for actual in (r"1/\frac{2}{3}\sqrt{2}", "\\frac{2}{3}\n\\sqrt{2}",
                   r"\frac{x}{2}\sqrt{2}", r"\frac{1}{2}\sqrt{2", r"\frac{1}{2}3"):
        assert verify("0", actual).equivalent is None
    assert verify("0", r"\frac{0}{1}\sqrt{-1}").status == "inconclusive"
    assert verify("0", r"\frac{0}{0}\sqrt{2}").status == "inconclusive"
    grader = Verifier(work=160, completion=True)
    actual = "解答\n" + r"\boxed{\frac{1}{2}\sqrt{4294967291}}"
    verdict = grader.verify("1", actual)
    assert (verdict.status, verdict.side, verdict.offset) == (
        "resource_limit_exceeded", "actual", actual.encode().index(b"\\sqrt"))
    assert grader.verify("3", r"\boxed{\frac{3}{2}\sqrt{4}}").equivalent is True


def test_undefined_unsupported_and_ambiguous_inputs():
    for answer in ("sqrt(-1)", "0*sqrt(-1)", "1/(sqrt(8)-2sqrt(2))"):
        assert verify("0", answer).status == "inconclusive"
    for answer in ("sqrt(x^2)", "sqrt(sqrt(2))", "1/2sqrt(3)", "x*sqrt(3)",
                   "1/(1+sqrt(2)+sqrt(3))", "x in [0,sqrt(2)]", "sqrt(2)<2"):
        assert verify("0", answer).status == "unsupported_expression"
    for answer in (r"\sqrt[3]{8}", r"\sqrt12", "sqrt(2", "sqrt2"):
        assert verify("0", answer).equivalent is None
    completion = Verifier(completion=True)
    assert completion.verify("sqrt(2)", r"Final: \boxed{\sqrt{8}/2}.").equivalent is True
    for text in (r"Final: \sqrt \boxed{2}.", r"Final: sqrt \boxed{2}.",
                 r"Final: \sqrt{\boxed{2}}.", r"Final: √ \boxed{2}."):
        assert completion.verify("2", text).equivalent is None


def test_radical_resource_limits_and_recovery():
    v = Verifier(work=160)
    assert v.verify("1", "sqrt(4294967291)").status == "resource_limit_exceeded"
    assert v.verify("1", "sqrt(4294967296)").status == "resource_limit_exceeded"
    assert v.verify("sqrt(12)", "2sqrt(3)").equivalent is True
    primes = list(sp.primerange(2, 160))[:33]
    assert verify("1", "+".join(f"sqrt({p})" for p in primes)).status == "resource_limit_exceeded"
    large = "sqrt(4294967291)*sqrt(4294967279)*sqrt(5)"
    assert verify("1", large).status == "resource_limit_exceeded"
