"""Independent real-domain checks for automatic and declared rational functions."""
import random

import pytest
import sympy as sp
from verimath import Verifier


def test_exact_small_factor_proof_keeps_the_original_domain_at_64_bits():
    p = "x^8+17*x^7+5*x^3+3*x-1"
    q = "x^8+1"
    plain = f"({p})/({q})"
    expanded = "1+(17*x^7+5*x^3+3*x-2)/(x^8+1)"
    grade = Verifier(answer_type="rational_function", bits=64, cache_size=0)
    assert grade.verify(plain, expanded).equivalent is True
    assert grade.verify(expanded, plain + "+1").equivalent is False
    for factor, equal in [("x-1", False), ("x^2+3", True), ("3*x+1", False)]:
        product = f"(({factor})*({p}))/(({factor})*({q}))"
        assert grade.verify(plain, product).equivalent is equal
        assert grade.verify(product, plain + f"+0/({factor})").equivalent is True
    low = Verifier(answer_type="rational_function", bits=32)
    assert low.verify(plain, expanded).status == "resource_limit_exceeded"
    assert low.verify("1/x", "2/(2*x)").equivalent is True


def test_degree_loss_and_spurious_factors_cannot_cancel_over_the_rationals():
    grade = Verifier(answer_type="rational_function", cache_size=0)
    # Both polynomials reduce to multiples of x-3. Only the numerator
    # actually vanishes there, so the proposed factor must be rejected.
    a, b = "(x-3)*(x^6+1)", "(x-3)*(x^5+x+3)+65537"
    assert grade.verify(f"({a})/({b})", "(x^6+1)/(x^5+x+3)").equivalent is False
    assert grade.verify(f"({a})/({b})", f"1+(({a})-({b}))/({b})").equivalent is True
    # Reduction either loses a leading term or cannot invert a denominator.
    for factor in ("65537*x+1", "x+1/65537", "x-65537", "x-2^90"):
        full = f"(({factor})*(x^5+2))/(({factor})*(x^6+1))"
        reduced = "(x^5+2)/(x^6+1)"
        assert grade.verify(full, reduced).equivalent is False
        assert grade.verify(full, reduced + f"+0/({factor})").equivalent is True


def test_high_degree_cancellation_against_exact_factored_polynomials():
    rng = random.Random(65537)
    x = sp.Symbol("x")
    grade = Verifier(answer_type="rational_function", cache_size=0)

    def render(expr):
        return "(" + str(sp.expand(expr)).replace("**", "^") + ")"

    for _ in range(16):
        p = sum(rng.randint(-20, 20) * x**i for i in range(7)) + x**7
        q = x**8 + rng.randint(1, 30)
        a = sp.Rational(rng.randint(-9, 9), rng.randint(1, 8))
        b = sp.Rational(rng.randint(1, 11), rng.randint(1, 5))
        base = f"{render(p)}/{render(q)}"
        for factor, equal in [((x - a)**2, False), ((x - a)**2 + b, True)]:
            # q is strictly positive. Only a real zero of the extra
            # factor can change the domain of the original quotient.
            expanded = f"{render(p * factor)}/{render(q * factor)}"
            assert grade.verify(base, expanded).equivalent is equal
            assert grade.verify(base + "+0/" + render(factor), expanded).equivalent is True
            assert grade.verify(expanded, base + "+1").equivalent is False


def test_unlucky_modular_reduction_keeps_the_exact_fallback_available():
    # The image gcd is x - 1/128. Over Q there is no common root.
    # A speculative division could require a 120-bit denominator.
    grade = Verifier(answer_type="rational_function", bits=64)
    left = "(x^17+x^2-508)/(x^17-512)"
    right = "1+(x^2+4)/(x^17-512)"
    assert grade.verify(left, right).equivalent is True
    assert grade.verify(left, right + "+1").equivalent is False

    # Few, but very wide, coefficients. An optional reduction must
    # leave enough work for ordinary exact division.
    q = "((2^4000)*(x-2)^5)"
    for work in (1400, 1600, 1800, 2000, 3000, 10000):
        grade = Verifier(answer_type="rational_function", work=work, bits=4096)
        assert grade.verify(f"({q}+1)/{q}", f"1+1/{q}").equivalent is True


def test_polynomial_guards_against_exact_real_roots():
    rng = random.Random(1729)
    x = sp.Symbol("x")
    grade = Verifier(answer_type="rational_function", cache_size=0)
    for _ in range(32):
        degree = rng.choice([2, 3, 4])
        p = x**degree + sum(rng.randint(-4, 4)*x**i for i in range(degree))
        center = rng.randint(-3, 3)
        # Shared real root and unequal multiplicities test the guard GCD.
        shared = x - center
        left = str(sp.expand(shared**2 * p)).replace("**", "^")
        right = str(sp.expand(shared * (x**2+1))).replace("**", "^")
        a = f"({left})/({left})"
        b = f"({right})/({right})"
        roots = set(sp.Poly(p, x).real_roots())
        equal = roots <= {sp.Integer(center)}
        assert grade.verify(a, b).equivalent is equal, (a, b, roots)
        assert grade.verify(b, a).equivalent is equal
        assert grade.verify(a, f"({a}) + 1/101").equivalent is False


@pytest.mark.parametrize(("a", "b", "equal"), [
    ("1/(1/(x-1))", "x-1", False),
    ("0*(1/x)", "0", False),
    ("x^0", "1", True),
    ("(x/x)^0", "1", False),
    ("x^(-2)", "1/x^2", True),
    ("1/x+1/(x+1)", "(2*x+1)/(x^2+x)", True),
    ("(1/x)/(1/x)", "x/x", True),
    ("(x^2-2)/(x^2-2)", "(x^4-4)/(x^4-4)", True),
    ("(x^4+1)/(x^4+1)", "1", True),
    ("(x/3+1)/(x-1)", "(x+3)/(3*x-3)", True),
])
def test_arithmetic_and_cancellation(a, b, equal):
    grade = Verifier(answer_type="rational_function")
    assert grade.verify(a, b).equivalent is equal
    assert grade.prepare(a).compare(grade.prepare(b)).equivalent is equal


@pytest.mark.parametrize("value", ["x=1", "|x|", "sqrt(x/x)", "y/y", "1/(x-x)", "(0/(x-x))^0"])
def test_unsupported_and_undefined_inputs(value):
    grade = Verifier(answer_type="rational_function")
    r = grade.verify("1", value)
    assert r.equivalent is None and r.side == "actual"


@pytest.mark.parametrize(("options", "text"), [
    ({"degree": 2}, "1/(x^3+1)"),
    ({"bits": 8}, "1/(257*x)"),
    ({"work": 40}, "(x^4+2*x+1)/(x^4+2*x+1)"),
])
def test_bounded_work_and_recovery(options, text):
    grade = Verifier(answer_type="rational_function", **options)
    result = grade.verify("1", text)
    assert result.status == "resource_limit_exceeded" and result.equivalent is None
    assert grade.verify("1", "1").equivalent is True


def test_batch_extraction_and_cross_domain_preparation():
    grade = Verifier(answer_type="rational_function", variable="θ", completion=True)
    results = grade.verify_batch([("1", r"Final: \boxed{\theta/\theta}."),
                                  ("1", r"Final: \boxed{1}.")])
    assert [r.equivalent for r in results] == [False, True]
    assert results[0].witness == "θ = 0"
    assert grade.prepare("1").compare(Verifier().prepare("1")).equivalent is None


def test_explicit_restrictions_against_real_zero_sets():
    grade = Verifier(answer_type="rational_function")
    x = sp.Symbol("x")
    rng = random.Random(491)
    for _ in range(32):
        a, b, c = (rng.randint(-4, 4) for _ in range(3))
        p = x**2 + a*x + b
        q = x**2 + c
        def expr(v):
            return str(v.expand()).replace("**", "^")
        key = f"1; {expr(p)} != 0"
        # Restrictions conjoin. Both sides of a disequality must be defined.
        actual = f"1; 1/({expr(p)}) != 0, {expr(q)} != 0"
        same_domain = set(sp.Poly(q, x).real_roots()) <= set(sp.Poly(p, x).real_roots())
        assert grade.verify(key, actual).equivalent is same_domain, (p, q)
        assert grade.verify(actual, key).equivalent is same_domain
        # Divide by the same polynomial to preserve its original holes.
        assert grade.verify(key, f"({expr(p)})/({expr(p)})").equivalent is True


@pytest.mark.parametrize(("key", "actual", "equal"), [
    ("(x^2-1)/(x-1)", r"x+1,\quad x\ne 1", True),
    ("x/x", r"1;\qquad (x+1)/x\neq 1", True),
    ("x/x", "1; x!=0; x!=1", False),
    ("x/x", "1; x!=1", False),
    ("1", "1; x^4 != -1", True),
    ("1", "1; x/x != 0", False),
    ("1; x^2 != 2", "(x^4-4)/(x^4-4)", True),
    ("x^3-x", "x(x-1)(x+1)", True),
    ("-x*(x+1)^2", "-x(x+1)^2", True),
    ("1, x!=0", "x(1/x)", True),
    ("x*(x+1)", "x(x-1)", False),
])
def test_side_conditions_and_declared_variable_products(key, actual, equal):
    g = Verifier(answer_type="rational_function")
    assert g.prepare(key).compare(g.prepare(actual)).equivalent is equal


@pytest.mark.parametrize("actual", ["1, x=x", "1, x>0", "1, x!=0, 1", "1, 2!=3",
    "1, x!=x", "1, 1/(x-x)!=2", "1, x!=0 !=1", "1, y!=0",
    "1, x!=", "1; x!=0;", "1/x(x-1)", "x\n(x+1)", "x(1,2)"])
def test_unresolved_conditions_and_ambiguous_products(actual):
    r = Verifier(answer_type="rational_function").verify("1", actual)
    assert r.equivalent is None and r.side == "actual"


def test_restriction_offsets_limits_and_extraction():
    g = Verifier(answer_type="rational_function", variable="θ", completion=True)
    answer = r"Final: \boxed{1, θ≠θ}."
    r = g.verify("1", answer)
    assert r.status == "inconclusive" and r.offset == len(answer.split("≠")[0].encode())
    assert g.verify("θ/θ", r"Final: \boxed{1, \theta\ne 0}.").equivalent is True
    assert g.verify("1", r"Final: \boxed{1}, θ≠0.").equivalent is None
    assert g.verify("θ^2+θ", r"\theta\left(\theta+1\right)").equivalent is True
    g = Verifier(answer_type="rational_function", degree=2)
    assert g.verify("1", "1, x!=1, x!=2, x!=3").status == "resource_limit_exceeded"
    assert g.verify("1", "1, x^2!=-1").equivalent is True
    assert Verifier().verify("x*(x+1)", "x(x+1)").equivalent is None


@pytest.mark.parametrize("intro", [
    r"For x != 1, the final answer is \boxed{1}.",
    r"For x ≠ 1; thus the final answer is \boxed{1}.",
    "For θ!=1,\nThus,\nFinal answer: 1",
    r"If x is nonzero, the value is \(\boxed{1}\).",
    "When θ≠1,\nFinal answer: 1",
    "For positive θ,\nFinal answer: \\boxed{1}.",
    "For θ between 0 and 1,\nFinal answer:\n1",
    "For θ greater than zero, the answer is:\n\\[\\boxed{1}\\]",
])
def test_completion_keeps_conditions_with_the_answer(intro):
    grade = Verifier(answer_type="rational_function", variable="θ", completion=True)
    result = grade.verify("1", intro)
    assert result.equivalent is None and result.side == "actual" and result.offset is not None
    assert grade.verify("1", r"We used a formula. Thus, the answer is \boxed{1}.").equivalent is True


@pytest.mark.parametrize("mode", ["completion", "final_line"])
@pytest.mark.parametrize("options", [{}, {"answer_type": "rational_function"}])
def test_repeated_calculations_keep_the_original_domain(mode, options):
    grade = Verifier(extraction=mode, **options)

    def response(work, answer):
        if mode == "completion":
            answer = r"\boxed{" + answer + "}"
        return r"\[" + work + "\\]\nFinal answer: " + answer

    for body, answer in [
        ("x/x=1", "1"),
        (r"\frac{0}{x-1}=0", "0"),
        ("(x^2-1)/(x-1)=x+1", "x+1"),
        ("x+1+0*(x-1)^(-2)=x+1", "x+1"),
        ("x+1=x+1+0/(x-1)=x+1", "x+1"),
        ("1/(x+1)+0/(x-1)=1/(x+1)", "1/(x+1)"),
        ("-diff(atan(1/x),x)=1/(1+x^2)", "1/(1+x^2)"),
    ]:
        for key in (answer, "17"):
            result = grade.verify(key, response(body, answer))
            assert (result.equivalent, result.side) == (None, "actual")
            assert result.offset is not None

    good = response("(x+1)*(x^2+1)/(x^2+1)=x+1", "x+1")
    assert grade.verify("x+1", good).equivalent is True
    assert grade.verify("x+2", good).equivalent is False
    assert grade.verify("1", response("(x^2+1)/(x^2+1)=1", "1")).equivalent is True
    repeated = response("1/x=1/x=1/x", "1/x")
    for limits in ({"tokens": 12}, {"work": 48}):
        small = Verifier(extraction=mode, **limits, **options)
        assert small.verify("1/x", repeated).status == "resource_limit_exceeded"


def test_repeated_polynomial_reports_the_conflicting_link_in_utf8():
    grade = Verifier(variable="θ", completion=True)
    source = r"\[θ+1=θ+1+0/(θ-1)=θ+1\]" + "\n" + r"Final answer: \boxed{θ+1}"
    result = grade.verify("θ+1", source)
    assert (result.status, result.side) == ("inconclusive", "actual")
    assert result.offset == source.encode().index("θ+1+0".encode())


def test_declared_function_rejects_unchecked_quotients_in_prior_work():
    grade = Verifier(answer_type="rational_function", completion=True)
    end = "\n" + r"Final answer: \boxed{1/x}"
    for prefix in [
        r"\[1/x+0/(x-1)\]" + "\nWe simplify.",
        "The result is 1/x+0/(x-1).",
        r"\[1/x+0/(x-1)\]" + "\n" + r"\[1/x\]",
    ]:
        assert grade.verify("1/x", prefix + end).equivalent is None
    assert grade.verify("1/x", r"Check at \(x=3\)." + end).equivalent is True


def test_derivative_notation_in_a_derivation_is_not_a_repeated_quotient():
    grade = Verifier(completion=True)
    text = "Differentiate the polynomial:\n" + r"\[\frac{dy}{dx}=2x\]" + "\nFinal answer: 2x"
    assert grade.verify("2x", text).equivalent is True


@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_numeric_literal_cannot_hide_a_restricted_quotient(mode):
    grade = Verifier(extraction=mode)
    end = "\nFinal answer: 1"
    for work in ("x/x if x!=0", r"\frac{x}{x}", "x/x=0. The result is 1.",
                 r"\[x/x=1\]" + "\n" + r"\[1\]"):
        assert grade.verify("1", work + end).equivalent is None
    valid = "The result is (x^2+1)/(x^2+1)." + end
    assert grade.verify("1", valid).equivalent is True
    assert grade.verify("2", valid).equivalent is False


@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_introductory_prose_does_not_hide_an_excluded_input(mode):
    grade = Verifier(extraction=mode)

    def conclusion(number):
        final = r"\boxed{" + number + "}" if mode == "completion" else number
        return "\nFinal answer: " + final

    for intro in ("", "We get "):
        for key in (".5", "2"):
            actual = intro + ".5*x/x=.5" + conclusion(".5")
            assert grade.verify(key, actual).equivalent is None
    for left, right in [(r"\(", r"\)"), (r"\[", r"\]"), ("$", "$"), ("$$", "$$")]:
        # Check the last legal byte of a display, including its delimiters.
        for body in ("x/x", "x/x".rjust(512)):
            actual = "Discard " + left + body + right + "." + conclusion("1")
            for key in ("1", "2"):
                assert grade.verify(key, actual).equivalent is None


@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_repetition_offsets_after_connectors_and_empty_links(mode):
    grade = Verifier(extraction=mode)
    for intro in ("Thus,", "Hence,", "So,", "Therefore,"):
        assert grade.verify("x", intro + "\nFinal answer: x").equivalent is True

    for display in ("=x", "x=", "x==x", "x= =x"):
        source = r"\[" + display + "\\]\nFinal answer: x"
        result = grade.verify("x", source)
        assert (result.status, result.side) == ("inconclusive", "actual")
        assert result.offset == source.encode().rindex(b"x")


@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_a_condition_or_another_result_changes_the_scope_of_a_quotient(mode):
    grade = Verifier(extraction=mode)
    for prior in [
        "x^2/x=x and x must be 1.",
        r"\[x^2/x=x\] but the result is 7.",
        r"Discard \(x^2/x=x\).",
        r"Assume x>0. \[x^2/x=x\]",
        r"\[x\]" + "\n" + r"\[x^2/x=x\]",
        r"\[x^2/x=x\]" + "\n" + r"\[x\]",
    ]:
        text = prior + "\nFinal answer: x"
        for key in ("x", "x-1"):
            assert grade.verify(key, text).equivalent is None

    theta = Verifier(extraction=mode, variable="θ")
    assert theta.verify("1", r"\[\theta/\theta=1\]" + "\nFinal answer: 1").equivalent is None
    typed = Verifier(extraction=mode, answer_type="rational_function")
    for prior in ("Using a/a.", "Let a=x-1. We cancel a/a."):
        assert typed.verify("1", prior + "\nFinal answer: 1").equivalent is None
    for prior in ("We factored.", r"We used \frac{1}{2} as a coefficient."):
        assert typed.verify("1", prior + "\nFinal answer: 1").equivalent is True


def test_final_line_does_not_strip_domain_conditions():
    grade = Verifier(answer_type="rational_function", extraction="final_line")
    assert grade.verify("1", "For x != 0,\nFinal answer: 1").equivalent is None
    assert grade.verify("x/x", "Final answer: 1, x!=0").equivalent is True
    assert grade.verify("1", "We factored for clarity.\nFinal answer: 1").equivalent is True


@pytest.mark.parametrize("options", [{}, {"variables": "x,y"}, {"answer_type": "rational_function"}])
def test_visible_domain_conditions_survive_sentence_and_heading_boundaries(options):
    grader = Verifier(completion=True, **options)
    for condition in [
        "The expression is defined only for x != 0.",
        r"Assume \(x \ne 0\).",
        "At x=0 the expression is undefined.",
        "The formula holds only when x is positive.",
        "For x ≠ 0,",
        "Restrict the domain to x > 0.",
    ]:
        text = "解答\n" + condition + "\nSimplify.\nFinal answer: " + r"\boxed{x+1}"
        for key in ("x+1", "x-1"):
            verdict = grader.verify(key, text)
            assert (verdict.status, verdict.side) == ("inconclusive", "actual"), condition
            assert verdict.offset == text.encode().index(b"x+1")
    final = Verifier(extraction="final_line", **options)
    assert final.verify("x+1", "The domain is x != 0.\nSimplify.\nFinal answer: x+1").equivalent is None
    for prior in [
        "<think>Assume x != 0.</think>",
        "Substitute x=0 to check the formula. Thus the answer is ",
        "For x=2 we obtain 3. Thus the answer is ",
        r"Since \(h \ne 0\), simplify x + h/h. Thus the answer is ",
        "The earlier function f(x) is even. Thus the answer is ",
        "The power of x^3 is odd. Thus the answer is ",
        "The maximum occurs when x=m (where m>0). Thus the answer is ",
        "The identity holds for all x. The answer is ",
        "We factored for clarity. Thus the answer is ",
    ]:
        text = prior + r"\boxed{x+1}"
        assert grader.verify("x+1", text).equivalent is True
        assert grader.verify("x-1", text).equivalent is False


@pytest.mark.parametrize("variable,spelling", [("x", "x"), ("t", "t"), ("θ", "θ"), ("θ", r"\theta")])
@pytest.mark.parametrize("separator", [",", ";", ".", "，", "；", "。"])
def test_domain_history_respects_clause_boundaries_and_byte_offsets(variable, spelling, separator):
    grade = Verifier(variable=variable, completion=True)
    answer = variable + "+1"
    end = f"\nFinal answer: {answer}"
    for prior in [f"We simplify{separator} Assume {spelling} > 0",
                  f"Assume {spelling} > 0{separator} We simplify",
                  f"First{separator}{separator} Assume {spelling} > 0{separator} We simplify"]:
        text = prior + end
        result = grade.verify(answer, text)
        assert (result.status, result.side, result.offset) == (
            "inconclusive", "actual", text.encode().rindex(answer.encode()))
    example = f"We simplify{separator} For {spelling}=2 we get 3" + end
    assert grade.verify(answer, example).equivalent is True


def test_domain_history_uses_the_declared_greek_variable():
    grader = Verifier(variable="θ", completion=True)
    assert grader.verify("θ", r"For \theta>2. Simplify. Thus \boxed{θ}").equivalent is None
    assert grader.verify("θ", r"At θ=2 we checked. Thus \boxed{θ}").equivalent is True


def test_declared_fraction_arithmetic_preserves_domain_through_operations():
    v = Verifier(variables="x,y")
    for left, right in [
        ("1/x+1/y", "(x+y)/(x*y)"),
        ("(x/y)^2", "x^2/y^2"),
        ("(x/y)/(x/y)", "x*y/(x*y)"),
        ("(x/y)^0", "y/y"),
        ("0*(1/(x-y))", "0/(y-x)"),
        ("(x+y)/(x-y)", "(-2y-2x)/(2y-2x)"),
    ]:
        assert v.prepare(left).compare(v.prepare(right)).equivalent is True
        assert v.verify(right, f"({left})+1").equivalent is False
    for left, right in [
        ("x", "1/(1/x)"), ("x/y", "(x*x)/(x*y)"),
        ("y/y", "x/x"), ("x/y=1", "x=y"), ("1", "(x/y)^0"),
        ("0", "0/(x-x)"), ("1", "(x/y)/(x/y)"),
        ("x/(y+1)", "x/y+1"),
    ]:
        assert v.verify(left, right).equivalent is None


def test_calculus_preserves_holes_and_rejects_improper_integrals():
    v = Verifier(answer_type="rational_function")
    d = v.prepare("diff((x^2-1)/(x-1),x)")
    assert d.verify("1, x!=1").equivalent is True
    assert d.verify("1").equivalent is False
    assert v.verify("diff(1/x,x)", "-1/x^2").equivalent is True
    assert v.verify("diff(1/x,x)", "1/x^2").equivalent is False
    assert v.verify("integrate(x^2,x,-1,2)", "3").equivalent is True
    for body in ("1/x", "x/x", "0*(1/x)", "(1/x)^0", "(x^2-1)/(x-1)"):
        assert v.verify("0", f"integrate({body},x,-1,1)").equivalent is None


def test_derivative_orders_and_domain_preserving_rational_recurrence():
    v = Verifier(answer_type="rational_function")
    for order in range(7):
        x = sp.Symbol("x")
        expr = (x + 2) / (x - 1)**3
        result = sp.cancel(sp.diff(expr, x, order))
        written = str(result).replace("**", "^")
        key = v.prepare(f"diff((x+2)/(x-1)^3,x,{order})")
        assert key.verify(written).equivalent is True
        assert key.verify(f"1+({written})").equivalent is False
    # A reduced denominator of degree nine fits even though squaring the
    # original denominator as a temporary would have exceeded this limit.
    low = Verifier(answer_type="rational_function", degree=9)
    assert low.verify("diff(1/x^8,x)", "-8/x^9").equivalent is True
    assert low.verify("0", "diff(1/x^8,x,2)").status == "resource_limit_exceeded"
    for n in (0, 2, 16):
        derivative = f"diff((x^2-1)/(x-1),x,{n})"
        formula = "x+1" if n == 0 else "0"
        assert v.verify(derivative, f"{formula}, x!=1").equivalent is True
        assert v.verify(derivative, formula).equivalent is False
    for bad in ["diff(1/0,x,0)", "diff(0,x,1/2)", "diff(x,x,2.0)", "diff(x,x,+1)"]:
        assert v.verify("0", bad).equivalent is None
    assert v.verify("0", "diff(x,x,129)").status == "resource_limit_exceeded"
    text = "diff(θ,θ,129)"
    large = Verifier(variable="θ").verify("0", text)
    assert (large.status, large.offset) == ("resource_limit_exceeded", text.encode().index(b"129"))


def test_arctangent_chain_rule_against_independent_rational_derivatives():
    x = sp.Symbol("x", real=True)
    auto = Verifier(cache_size=0)
    typed = Verifier(answer_type="rational_function", cache_size=0)
    for k, (p, q) in enumerate([
        (x, 1), (-2*x+1, x+3), (2*x, 1-x**2), (1, x),
        (x**2-1, x-1), (x**2+2, x**2+1), (x**2+1, x**2-2),
    ]):
        name = ("atan", "arctan", r"\arctan")[k % 3]
        arg = f"({p})/({q})".replace("**", "^")
        # All written zeros of q are excluded, including any that SymPy
        # removes before differentiation. The slope has no other real poles.
        guard = str(q).replace("**", "^")
        holes = bool(sp.Poly(q, x).real_roots())
        for n in (1, 2, 3):
            actual = f"diff({name}({arg}),x,{n})"
            exact = sp.cancel(sp.diff(sp.atan(p/q), x, n))
            formula = str(exact).replace("**", "^")
            expected = f"({formula})+0/({guard})"
            assert typed.verify(formula, actual).equivalent is (not holes)
            assert typed.verify(expected, actual).equivalent is True
            assert typed.verify(expected + "+1", actual).equivalent is False
            assert auto.verify(formula, actual).equivalent is (None if holes else True)
            assert auto.prepare(actual).compare(auto.prepare(expected)).equivalent is True
            assert auto.verify(expected + "+1", actual).equivalent is None


def test_arctangent_linear_combinations_keep_original_exclusions():
    typed = Verifier(answer_type="rational_function")
    for expected, source in [
        ("0", "diff(atan(-7),x,128)"),
        ("0", "diff(atan(0),x,0)"),
        ("0", "diff(pi,x)"),
        ("0", "diff(sqrt(2),x)"),
        ("0, x!=0", "diff(atan(x/x),x,128)"),
        ("0, x!=0", "diff(atan(x)+atan(1/x),x)"),
        ("0, x!=0", "diff(0*atan(1/x),x)"),
        ("0, x!=1", "diff(atan(1/(x-1))-atan(1/(x-1)),x)"),
        ("1/(1+x^2), x!=0", "diff((x/x)*atan(x),x)"),
        ("2/(1+x^2), x^2!=1", "diff(atan(2*x/(1-x^2)),x)"),
        ("(2*x+1)/(1+x^2)", "diff(atan(x)+ln(1+x^2),x)"),
        ("(x+1)/(1+x^2)", "diff(atan(x)+ln(1+x^2)/2,x)"),
        ("-2*x/(1+x^2)^2", "diff(diff(atan(x),x),x)"),
        ("6*x-2*x/(1+x^2)^2", "diff(atan(x)+x^3,x,2)"),
        ("(1+x^4)/(2*x), x!=1", "1/diff(atan(x^2*(x-1)/(x-1)),x)"),
    ]:
        assert typed.verify(expected, source).equivalent is True, source
        if "," in expected:
            assert typed.verify(expected.split(",")[0], source).equivalent is False, source
    assert typed.verify("-1/(1+x^2)", "diff(atan(1/x),x)").witness == "x = 0"
    assert Verifier().verify("0", "diff(atan(x)+atan(1/x),x)").equivalent is None


def test_inferred_derivatives_respect_argument_and_answer_boundaries():
    grade = Verifier()
    assert grade.verify("0", "diff(atan(0),x)").equivalent is True
    assert grade.verify("1", "diff(atan(0),x)").equivalent is False
    assert grade.verify("-1/x^2", "0+diff(1/x,x)").equivalent is True
    assert grade.verify("-1/x^2", "diff(x^-1,x)+0").equivalent is True
    greek = Verifier(variable="θ")
    call = r"diff(\arctan\left(\theta\right),θ)"
    assert greek.verify("1/(1+θ^2)", call).equivalent is True
    long = call[:-1] + ",129)"
    limit = greek.verify("0", long)
    assert (limit.status, limit.side, limit.offset) == (
        "resource_limit_exceeded", "actual", long.encode().index(b"129")
    )
    key = "1/(1+x^2)"
    box = "\n" + r"Final answer: \boxed{diff(atan(x),x)}"
    answers = [
        r"\[1/(1+x^2)=diff(atan(x),x)\]" + box,
        r"\[1/(1+x^2)=-diff(atan(1/x),x)\]" + box,
        r"For x>0" + box,
        "Final answer: 0" + box,
    ]
    results = Verifier(completion=True).verify_batch([(key, s) for s in answers])
    assert [r.equivalent for r in results] == [True, None, None, None]


@pytest.mark.parametrize("options", [{}, {"answer_type": "rational_function"}])
def test_a_known_derivative_cannot_substitute_for_the_function(options):
    grade = Verifier(**options)
    key = "1/(1+x^2)"
    for actual in [
        "atan(x)", "diff(atan(x),x,0)", "diff(atan(x),x,-1)", "diff(atan(x),x,1/2)",
        "diff(atan(x),y)", "diff(atan x,x)", "diff(atan(x)^2,x)", "diff(x*atan(x),x)",
        "diff(1/atan(x),x)", "diff(atan(x)*atan(x),x)", "diff(atan(1/(x-x)),x)",
        "diff(atan(sqrt(x)),x)", "diff(atan(ln(x)),x)", "diff(atan(x),x)+atan(x)",
        "diff(atan(x),x),1/x", "diff(atan(x),x)+0*diff(atan(1/(x-x)),x)",
    ]:
        result = grade.verify(key, actual)
        assert result.equivalent is None and result.side == "actual", actual
    for limits in [{"work": 40}, {"tokens": 6}, {"depth": 2}, {"degree": 4}]:
        restricted = Verifier(**options, **limits)
        result = restricted.verify("0", "diff(atan((x^3+1)/(x^2-1)),x,3)")
        assert result.status == "resource_limit_exceeded"
        assert restricted.verify("1", "1").equivalent is True


def test_mixed_orders_and_guard_powers():
    v = Verifier(variables="x,y")
    assert v.verify("diff(diff(x^3*y^2,x,2),y,2)", "12x").equivalent is True
    assert v.verify("diff((x+y)^5,y,1)", "5*(x+y)^3").equivalent is False
    assert v.verify("diff(x^3/y,x,2)", "6x/y").equivalent is True
    assert v.verify("diff(1/(x-y),x,4)", "24/(x-y)^5").equivalent is True
    assert v.verify("diff(1/(x-y),x,4)", "25/(x-y)^5").equivalent is False
    assert v.verify("diff((x-y)/(x-y),x,6)", "0/(x-y)^7").equivalent is True
    assert v.verify("diff((x-y)/(x-y),x,6)", "0").equivalent is None
    assert v.verify("0/(x-y)^3", "0/(x^3-y^3+1)").equivalent is None
    assert v.verify("diff(x/y,y,0)", "x/y").equivalent is True
    assert Verifier(bits=8).verify("0", "diff(x^8,x,8)").status == "resource_limit_exceeded"


def test_definite_integral_proves_original_real_domain():
    v = Verifier(answer_type="rational_function")
    for q in ["x^2+1", "(x^2-3)^2+1", "(x^2+1)^3"]:
        expression = f"integrate(x*({q})/({q}),x,0,2)"
        assert v.verify("2", expression).equivalent is True
        assert v.verify("-2", expression).equivalent is False
    for q in ["x^2-2", "(x-7)^2", "x^2", "x-x"]:
        assert v.verify("2", f"integrate(x*({q})/({q}),x,0,2)").equivalent is None
    assert v.verify("1", "integrate(1/(x^2+1),x,0,1)").equivalent is None


def test_rational_integrals_from_independently_differentiated_functions():
    grade = Verifier(answer_type="rational_function", workers=1, cache_size=0)
    x = sp.Symbol("x")
    rng = random.Random(12027)
    for i in range(24):
        a, b, c, h = (rng.randint(-3, 3) for _ in range(4))
        q = (x + h)**2 + rng.randint(1, 4)
        f = c*x**3/3 + ((a or 1)*x + b)/q**(1 + i % 3)
        lo, hi = sp.Rational(a, 3), sp.Rational(b, 2)
        exact = f.subs(x, hi) - f.subs(x, lo)
        # Supply expanded coprime polynomials, without a diff() shortcut.
        body = str(sp.cancel(sp.diff(f, x))).replace("**", "^")
        expression = f"integrate({body},x,{lo},{hi})"
        key = grade.prepare(expression)
        assert key.verify(str(exact)).equivalent is True, expression
        assert key.verify(str(exact + sp.Rational(1, 13))).equivalent is False
        reverse = f"integrate({body},x,{hi},{lo})"
        assert grade.verify(str(-exact), reverse).equivalent is True


def test_rational_integrals_prove_the_whole_primitive_and_domain():
    grade = Verifier(answer_type="rational_function")
    for expected, body in [
        ("1/2", "(1-x^2)/(1+x^2)^2"),
        ("-7/18", "diff(1/(1+x^2)+x/(x^2+2)^2,x)"),
        ("1/2", "diff(x/(x^4+1),x)"),
        ("1/2", "2*x/(1+x^2)^2+0/(1+x^2)"),
        ("3/2", "(x^4+2*x^2+2*x+1)/(1+x^2)^2"),
        ("1/2", "diff(2*x/(1+x^2)^2,x)"),
        ("-1/2", "diff(atan(x),x,2)"),
        ("1", "diff(ln(1+x^2),x,2)"),
    ]:
        assert grade.verify(expected, f"integrate({body},x,0,1)").equivalent is True
    # Even a zero-width interval or equal endpoint values cannot justify
    # discarding a nonrational part, a pole or a cancelled exclusion.
    for body in [
        "x/(1+x^2)", "(1-x^2+1/97)/(1+x^2)^2", "1/(1+x^2)^2",
        "1/x^3", "1/(x-7)^2", "2*x/(1+x^2)^2+0/(x-1)", "diff(atan(1/x),x,2)",
        "2*x/(1+x^2)^2+0/(x^2-2)", "diff(1/(1+x^2)+0/(x-3),x)",
    ]:
        for lo, hi in [(-1, 1), (1, 1)]:
            result = grade.verify("0", f"integrate({body},x,{lo},{hi})")
            assert result.status == "unsupported_expression" and result.side == "actual", body

    call = "integrate(2*x/(1+x^2)^2,x,0,1)"
    for other in [Verifier(), Verifier(answer_type="interval")]:
        assert other.verify("x=1/2", "x=" + call).equivalent is None
    assert Verifier(variables="x,y").verify("1/2", call).equivalent is None
    assert Verifier(answer_type="rational_function", degree=4).verify("1/2", call).equivalent is True
    # The endpoint itself fits in eight bits but 1 + 16^2 does not.
    small = Verifier(answer_type="rational_function", bits=8)
    assert small.verify("0", "integrate(2*x/(1+x^2)^2,x,0,16)").status == "resource_limit_exceeded"
    assert small.verify("1/2", call).equivalent is True
    for limits in [{"degree": 3}, {"depth": 1}, {"tokens": 12}, {"work": 220}]:
        bounded = Verifier(answer_type="rational_function", **limits)
        assert bounded.verify("0", call).status == "resource_limit_exceeded"
        assert bounded.verify("1", "1").equivalent is True


def test_symbolic_derivatives_and_definite_integrals_against_sympy():
    v = Verifier(variables="y,x", workers=1)
    x, y = sp.symbols("x y")
    rng = random.Random(843)

    def show(expr):
        return str(expr).replace("**", "^")

    for _ in range(24):
        a, b, c = (rng.randint(-5, 5) for _ in range(3))
        f = (x + a*y)**3 + b*x*y + c
        denom = x + y + c
        axis = rng.choice([x, y])
        lower, upper = sp.Rational(a, 3), sp.Rational(b, 2)
        for key, exact in [
            (f"diff({show(f)},{axis})", sp.diff(f, axis)),
            (f"integrate({show(f)},{axis},{lower},{upper})",
             sp.integrate(f, (axis, lower, upper))),
            (f"diff(({show(f)})/({show(denom)}),{axis})",
             sp.together(sp.diff(f/denom, axis))),
        ]:
            answer = show(exact)
            assert v.verify(key, answer).equivalent is True, (key, answer)
            assert v.verify(key, f"({answer})+1").equivalent is False


def test_calculus_scope_budget_and_prepared_keys():
    v = Verifier()
    assert v.verify("diff(diff(x^4,x),x)", "12x^2").equivalent is True
    assert v.verify("integrate(x^2,x,2,-1)", "-3").equivalent is True
    assert v.verify("integrate(2x+3,x,1/3,1/3)", "0").equivalent is True
    assert Verifier(variable="θ").verify(r"diff(\theta^3,θ)", "3θ^2").equivalent is True
    named = Verifier(variables="width,height")
    key = named.prepare("diff(width*height^2,height)")
    assert key.verify("2*width*height").equivalent is True
    assert key.verify("height^2").equivalent is False
    assert key.verify("diff(width*height^2,depth)").equivalent is None
    for bad in ["diff(1/x,x)", "diff(tan(x),x)", "diff(x,y)", "diff(x,x,-1)",
                "integrate(x,x)", "integrate(x,x,0,x)", "integrate(1/x,x,-1,1)",
                "integrate(x,x,1,2,3)", "diff(x,x) + C"]:
        assert v.verify("0", bad).equivalent is None
    for limits, expr in [
        ({"bits": 8}, "integrate(x^2,x,0,16)"),
        ({"tokens": 5}, "diff(x,x)"),
        ({"work": 30}, "integrate(x^2,x,0,2)"),
        ({"degree": 3}, "diff(x^4,x)"),
        ({"depth": 2}, "diff(diff(diff(x,x),x),x)"),
    ]:
        assert Verifier(**limits).verify("0", expr).status == "resource_limit_exceeded"
    assert Verifier(variables="x,y", degree=2).verify("1/x", "diff(1/(x+y)^2,x)").status == "resource_limit_exceeded"
    comp = Verifier(completion=True)
    assert comp.verify("2x", r"Final answer: \boxed{diff(x^2,x)}").equivalent is True
    assert comp.verify("2x", "If x>0.\nFinal answer: diff(x^2,x)").equivalent is None
    assert comp.verify("2x", "Answer: x.\nFinal answer: diff(x^2,x)").equivalent is None


def test_substitutions_are_simultaneous_and_do_not_capture_other_images():
    v = Verifier(variables="x,y")
    for key, actual in [
        ("y-x", "subs(x-y,x,y,y,x)"),
        ("y", "subs(x,x,y,y,1)"),
        ("3*x", "subs(subs(x+y,x,2*y),y,x)"),
        ("1/y", "subs(x,x,1/y,y,0)"),
        ("y/x", "subs(x/y,x,y,y,x)"),
        ("(x+y)^2/(x*y)^2", "subs((x+y)^2,x,1/y,y,1/x)"),
        ("x/(x+y)", "subs(x/(x+y),x,2*x,y,2*y)"),
        ("2*y*(x+1)", "diff(subs(x*y,x,y^2,y,x+1),y)"),
        ("(x+1)/y", "subs(x+1,y,1/y)/y"),
    ]:
        assert v.verify(key, actual).equivalent is True
    assert v.verify("1", "subs(x,x,y,y,1)").equivalent is False
    assert v.verify("0", "subs(1/(x-y),x,y)").equivalent is None
    assert v.verify("x", "subs(x,y,1/y)").equivalent is None
    assert v.verify("x*y/y", "subs(x,y,1/y)").equivalent is True
    assert v.verify("x", "subs(x,y,1/(x-x))").equivalent is None
    assert Verifier(variables="subs,x").verify("x+subs", "subs+x").equivalent is True
    assert Verifier(variables="θ,y").verify("θ+y+1", "subs(θ+y,θ,y,y,θ+1)").equivalent is True


def test_composition_maps_holes_and_checks_even_unused_replacements():
    v = Verifier(answer_type="rational_function")
    for key, restricted, formula in [
        ("x", "x; x!=0", "subs(1/x,x,1/x)"),
        ("x^2+1", "x^2+1; x^2!=1", "subs((x^2-1)/(x-1),x,x^2)"),
        ("0", "0; x!=1", "subs(0,x,1/(x-1))"),
        ("0", "0; x!=1", "subs(0*(1/x),x,x-1)"),
        ("1/(x+2)", "1/(x+2); x!=1", "subs(1/(x+1),x,(x^2-1)/(x-1))"),
        ("2*x", "2*x; x^2!=1", "diff(subs((x^2-1)/(x-1),x,x^2),x)"),
    ]:
        assert v.verify(key, formula).equivalent is False
        assert v.verify(restricted, formula).equivalent is True
    for arg in ["0", "x-x", "0/x"]:
        assert v.verify("1", f"subs((1/x)^0,x,{arg})").status == "inconclusive"
    assert v.verify("0", "subs(0*(1/x),x,x^2+1)").equivalent is True
    assert v.verify("1", "subs(x/x,x,x^2+1)").equivalent is True
    assert v.verify("0", "subs(x/x,x,0)").equivalent is None


def test_substitution_composes_before_or_after_differentiation_and_preserves_diagnostics():
    v = Verifier()
    assert v.verify("24*x^2", "diff(subs(x^3,x,2*x),x)").equivalent is True
    assert v.verify("12*x^2", "subs(diff(x^3,x),x,2*x)").equivalent is True
    assert v.verify("12*x^2", "diff(subs(x^3,x,2*x),x)").equivalent is False
    assert v.verify("13/3", "integrate(subs(x^2,x,2*x+1),x,0,1)").equivalent is True
    assert v.prepare("(x+1)^2").verify("(subs(x^2,x,x+1))").equivalent is True
    for bad in ["subs(x,y,2)", "subs(x,2,1)", "subs(x,x+1,1)", "subs(x,x,1,)",
                "subs(x)", "subs(x,x)", "subs(x,x,1,x,2)", "subs(x,x,1/x)"]:
        assert v.verify("1", bad).equivalent is None
    duplicate = "subs(θ,θ,2,θ,1)"
    result = Verifier(variable="θ").verify("2", duplicate)
    assert result.side == "actual" and result.offset == len("subs(θ,θ,2,".encode())
    for limits, expr in [
        ({"bits": 8}, "subs(x^8,x,2*x)"),
        ({"degree": 8}, "subs(x^3,x,x^3)"),
        ({"degree": 8, "variables": "x,y"}, "subs(x^3*y,x,y^3)"),
        ({"depth": 0}, "subs(x,x,1)"),
        ({"tokens": 7}, "subs(x,x,1)"),
        ({"work": 12}, "subs(x,x,1)"),
    ]:
        assert Verifier(**limits).verify("1", expr).status == "resource_limit_exceeded"
    comp = Verifier(completion=True)
    assert comp.verify("3", r"Final answer: \boxed{subs(x+1,x,2)}").equivalent is True
    assert comp.verify("3", "If x>0.\nFinal answer: subs(x+1,x,2)").equivalent is None
    assert comp.verify("3", "Answer: 2.\nFinal answer: subs(x+1,x,2)").equivalent is None


def test_composed_sparse_polynomials_against_independent_sympy_expansion():
    x, y = sp.symbols("x y")
    rng = random.Random(25071)
    v = Verifier(variables="x,y", cache_size=0)

    def show(p):
        return str(p).replace("**", "^")

    for _ in range(40):
        a, b, c, d = (rng.randint(-4, 4) for _ in range(4))
        f = (x + a*y)**3 + b*x*y - y**2 + c
        left, right = y + c*x, x**2 + d
        expanded = sp.expand(f.subs({x: left, y: right}, simultaneous=True))
        actual = f"subs({show(f)},x,{show(left)},y,{show(right)})"
        assert v.verify(show(expanded), actual).equivalent is True
        assert v.verify(show(expanded + 1), actual).equivalent is False


def test_unrestricted_fraction_certificate_is_symmetric_and_preserves_partial_domains():
    v = Verifier(variables="x,y,z")
    # Positive definite, shifted semidefinite, univariate repeated, and
    # a higher-degree polynomial with only same-sign even powers.
    for q in ["x^2+x*y+y^2+1", "(x-y+2)^2+1", "-(x+y-z)^2-3",
              "(y^2+y+1)^4", "y^4+x^2*z^2+1"]:
        written = f"((x+y)*({q}))/({q})"
        assert v.verify("x+y", written).equivalent is True
        assert v.verify(written, "x+y").equivalent is True
        assert v.verify(written, "x-y").equivalent is False
        assert v.verify("1/2+y", f"integrate({written},x,0,1)").equivalent is True
        assert v.verify("1/x", f"({q})/(x*({q}))").equivalent is True
        assert v.verify(f"({q})/(x*({q}))", "1/x").equivalent is True
    for q in ["x-y", "(x-y+2)^2", "x^2+4*x*y+y^2+1", "x^2+2*y+1",
              "y^4-2*y^2+1", "(z-7)^2", "z+1"]:
        written = f"((x+y)*({q}))/({q})"
        assert v.verify("x+y", written).equivalent is None
        assert v.verify(written, "x+y").equivalent is None
        # A hole outside the bounds still disqualifies unrestricted reduction.
        assert v.verify("1/2+y", f"integrate({written},x,0,1)").equivalent is None
    assert v.verify("0", "1/(1+x^2+y^2)").equivalent is False
    assert v.verify("1", "integrate(1/(1+x^2+y^2),x,0,1)").equivalent is None
    assert v.verify("2*x", "subs(2*x,y,1/(1+x^2))").equivalent is True
    assert v.verify("2*x", "subs(2*x,y,1/(1-x^2))").equivalent is None


def test_sparse_denominator_elimination_requires_strict_positivity():
    v = Verifier(variables="x,y", cache_size=0)
    for a in (-3, -1, 1, 2):
        for c in (-2, 0, 3):
            for sign in (-1, 1):
                # Every affine square reaches zero, and both sides of
                # zero occur for a negative shift. Strictness is essential.
                q = f"({sign})*((x+({a})*y+1)^2+({c}))"
                candidate = f"integrate((x^2*({q}))/({q}),x,0,1)"
                assert v.verify("1/3", candidate).equivalent is (True if c > 0 else None)


def test_finite_limits_are_distinct_from_evaluation_and_from_taylor_centers():
    v = Verifier(answer_type="rational_function")
    for key, actual in [
        ("2", "limit((x^2-1)/(x-1),x,1)"),
        ("1", "limit(x/x,x,0)"),
        ("0", "limit(0/x,x,0)"),
        ("1/2", "limit(1/x,x,subs(x,x,2))"),
        ("3", "limit(x,x,coeff(x^3,x,1,2))"),
        ("2", "limit((2*x^2+3)/(x^2-1),x,+inf)"),
        ("2", r"limit((2*x^2+3)/(x^2-1),x,-\infty)"),
        ("0", "limit((x+3)/(x^2+1),x,∞)"),
        ("1/2", "integrate(x,x,0,subs(x,x,1))"),
        ("x+1", "taylor((x^2-1)/(x-1),x,0,2)"),
        ("3/2-3*x/4+x^2/8", "taylor(1/x,x,2,2)"),
        ("1/8", "coeff(1/x,x,2,2)"),
        ("16", "coeff(1/(1-x),x,1/2,3)"),
        ("1/(1+x)", "1/taylor(1/(1-x),x,0,1)"),
        ("1", "coeff(diff((x^2-1)/(x-1),x),x,0,0)"),
    ]:
        assert v.verify(key, actual).equivalent is True, actual
        assert v.verify(f"({key})+1", actual).equivalent is False, actual
    assert v.verify("x+1; x!=1", "taylor((x^2-1)/(x-1),x,0,2)").equivalent is False
    for actual in ["limit(1/x,x,0)", "limit(x,x,inf)", "limit(1/(x-x),x,0)",
                   "limit(x,x,x/x)", "limit(x,x,1/0)", "limit(x,x,inf+1)",
                   "integrate(x,x,0,x/x)", "coeff(1/x,x,0,1)", "taylor(0/x,x,0,0)",
                   "taylor(1/(1/x),x,0,2)", "coeff((x^2-1)/(x-1),x,1,0)",
                   "taylor((1/x)^0,x,0,1)", "taylor(x,x,1,-1)", "coeff(x,y,0,1)",
                   "taylor(x,x,0,1/2)", "limit(x,x,0,2)"]:
        assert v.verify("0", actual).equivalent is None, actual
    assert Verifier().verify("2*x-1", "taylor(x^2,x,1,1)").equivalent is True
    assert Verifier().verify("1", "limit(x/x,x,0)").equivalent is None
    assert Verifier(variables="limit,x").verify("x+limit", "limit+x").equivalent is True


def test_series_coefficient_against_exact_derivative_and_truncation():
    v = Verifier(answer_type="rational_function")
    x = sp.Symbol("x")
    f = (x**2 - 2*x + 3) / (1 + x**2)
    written = str(f).replace("**", "^")
    for center in (0, -1, sp.Rational(3, 2)):
        partial = sp.Integer(0)
        for n in range(6):
            c = sp.cancel(sp.diff(f, x, n).subs(x, center)/sp.factorial(n))
            partial += c * (x - center)**n
            poly = str(sp.expand(partial)).replace("**", "^")
            assert v.verify(str(c), f"coeff({written},x,{center},{n})").equivalent is True
            assert v.verify(poly, f"taylor({written},x,{center},{n})").equivalent is True


def test_series_uses_shared_resource_limits_and_reports_the_offending_argument():
    for limits, source in [
        ({"degree": 2}, "taylor(1/(1-x),x,0,3)"),
        ({"bits": 8}, "coeff(1/(1-2*x),x,0,9)"),
        ({"tokens": 6}, "limit(x,x,1)"),
        ({"depth": 0}, "limit(x,x,1)"),
        ({"work": 30}, "coeff(1/(1-x),x,0,9)"),
    ]:
        verdict = Verifier(answer_type="rational_function", **limits).verify("1", source)
        assert verdict.status == "resource_limit_exceeded"
    v = Verifier(variable="θ", answer_type="rational_function")
    for source, at in [("taylor(θ,θ,0,129)", "129"), ("coeff(1/θ,θ,0,3)", "0"),
                       ("limit(θ,θ,1/0)", "/")]:
        verdict = v.verify("1", source)
        assert verdict.side == "actual" and verdict.offset == source.encode().index(at.encode())
    comp = Verifier(completion=True, answer_type="rational_function")
    assert comp.verify("1", r"Final answer: \boxed{limit(x/x,x,0)}").equivalent is True
    assert comp.verify("1", r"If x>0. Thus \boxed{limit(x/x,x,0)}").equivalent is None


@pytest.mark.parametrize(("degree", "written", "reduced"), [
    (4, "1/(x-1)^4 + 1/(x-1)^3", "x/(x-1)^4"),
    (4, "1/(x-1)^3 - 1/(x-1)^4", "(x-2)/(x-1)^4"),
    (3, "1/((x-1)*(x-2))-2/((x-1)*(x-3))", "-1/((x-2)*(x-3)), x!=1"),
    (3, "((x-1)^3/(x+1)^3)*((x+1)^3/(x-1)^3)", "1, x^2!=1"),
    (3, "((x-1)^3/(x+1)^3)/((1-x)^3/(x+1)^3)", "-1, x^2!=1"),
    (3, "(x^3/(x-2)^3)/(-2*x^3/(x-2)^3)", "-1/2, x!=0, x!=2"),
    (2, "(x+1)/(x-1)+(-x-1)/(x-1)", "0, x!=1"),
    (2, "0/((x+1)/(x-1))", "0, x^2!=1"),
])
def test_cancel_before_expansion_without_erasing_the_original_domain(degree, written, reduced):
    v = Verifier(answer_type="rational_function", degree=degree)
    form = v.prepare(written)
    assert form.compare(v.prepare(reduced)).equivalent is True
    assert v.verify(reduced, written).equivalent is True
    assert form.verify(f"({written})+1").equivalent is False
    if "," in reduced:
        assert form.verify(reduced.split(",")[0]).equivalent is False


def test_reduced_operations_keep_domain_degree_and_undefined_inputs_bounded():
    v = Verifier(answer_type="rational_function", degree=3)
    for expr in (
        "1/(x-1)^3+1/(x+1)^3", "x^3*x", "(1/x^2)*(1/x^2)",
        "0/(x-1)+0/(x-2)+0/(x-3)+0/(x-4)",
    ):
        assert v.verify("1", expr).status == "resource_limit_exceeded", expr
    for expr in ("0/(1/x-1/x)", "(1/(x-x))^0", "(0/(x-x))*(x-x)"):
        assert v.verify("0", expr).equivalent is None, expr


@pytest.mark.parametrize("options", [{}, {"variables": "x,y"}, {"answer_type": "rational_function"}])
@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_restriction_after_a_quantifier_or_attached_to_the_variable(options, mode):
    v = Verifier(extraction=mode, **options)
    for prior in [
        "Assume that x > 0.", "For all x > 0.", "For every strictly positive x.",
        "Let x be a positive integer.", "Take x to be negative.", "Only for x=1.",
        "x cannot equal zero.", "0 < x is required.", "x is strictly greater than zero.",
        r"For any real \(x \leq 2\).", "x must satisfy x > 0.", "x is positive.",
        "x > 0 is required.", "x is never 0.", "x is never zero.", "x = 1 only.",
        "Assume that x = 1.", "x must be a positive integer.", r"\(x\) is negative.",
        "x belongs to positive real numbers.", r"x \in (0,\infty).", "x in (0,inf).",
        "x ∈ ℤ.", r"x \notin \{0\}.", "x is required to be strictly negative.",
    ]:
        text = "π\n" + prior + "\nWe simplify.\nFinal answer: " + r"\boxed{x+1}"
        for key in ("x+1", "x-1"):
            result = v.verify(key, text)
            assert (result.status, result.side, result.offset) == (
                "inconclusive", "actual", text.encode().rindex(b"x+1")), (prior, result)
    for prior in [
        "For all real x.", "For x=2 we get 3.", "The value of f(x) is positive.",
        "For every real x the square is nonnegative.", "If x=2 we get 3.",
        r"To check if \(x=1\) is a root we substitute it.",
        r"The identity holds for every \(x \in \mathbb{R}\).",
        r"\(x=1\) is the only fixed point.",
        "The exponent of x^4 is an integer.", r"Use \(x=3\) to check.",
        "We look up x in the table.", "The earlier value h is positive.",
        "The coefficient of x is positive.", "The slope at x is negative.",
        "Solving for x gives a rational function.", "Solving for x gives the integral.",
        "The exponent of x is even.", "The sum y+x is an integer.",
    ]:
        text = prior + "\nWe simplify.\nFinal answer: x+1"
        assert v.verify("x+1", text).equivalent is True, prior
        assert v.verify("x-1", text).equivalent is False, prior


def test_a_simplification_to_a_constant_does_not_remove_the_declared_domain():
    for cfg in [{"answer_type": "rational_function"}, {"variables": "x,y"}]:
        v = Verifier(completion=True, **cfg)
        assert v.verify("1", "For all x > 0.\nWe simplify.\nFinal answer: 1").equivalent is None
        assert v.verify("1", "For all real x.\nWe simplify.\nFinal answer: 1").equivalent is True
    v = Verifier(answer_type="rational_function", completion=True)
    assert v.verify("2/x", "Assume that x > 0.\nDifferentiate.\nFinal answer: 2/x").equivalent is None


@pytest.mark.parametrize(("a", "b"), [
    ("x/(x-1)", "1+1/(x-1)"),
    (r"\frac{1}{x}", "x^(-1)"),
    ("1/(1/x)", "x^2/x"),
    ("(x-1)*(x^2+1)/(x^2+1)", "x-1"),
    ("1/x+0/(x^2+1)", "1/x"),
    ("x+0/(x^2-2)", "x+0/(x^4-4)"),
])
def test_automatic_rational_identities_require_equal_real_domains(a, b):
    grade = Verifier()
    left, right = grade.prepare(a), grade.prepare(b)
    assert left.compare(right).equivalent is True
    assert right.compare(left).equivalent is True
    assert left.verify(b).equivalent is True
    assert all(r.equivalent is True for r in grade.verify_batch([(a, b), (b, a)]))


@pytest.mark.parametrize(("a", "b"), [
    ("x/(x-1)", "x/(x+1)"),
    ("x^2/x", "x"),
    ("1/(1/x)", "x"),
    ("x", "x+0/(x^3-2)"),
    ("x+1", "(x^2-1)/(x-1)"),
    ("1/(x-1)", "(x+1)/(x^2-1)"),
    ("1/(x/(x-1))", "(x-1)/x"),
])
def test_inferred_rules_do_not_decide_mismatches(a, b):
    grade = Verifier()
    for key, actual in [(a, b), (b, a)]:
        assert grade.verify(key, actual).status == "inconclusive"
        assert grade.prepare(key).compare(grade.prepare(actual)).equivalent is None
    assert Verifier(answer_type="rational_function").verify(a, b).equivalent is False


def test_automatic_rational_guards_against_independent_real_roots():
    x = sp.Symbol("x")
    rng = random.Random(314159)
    grade = Verifier()
    for _ in range(32):
        p = x**4 + sum(rng.randint(-4, 4)*x**i for i in range(4))
        # A common linear factor already excludes the center. Any other
        # real root of p would change the domain, despite the zero term.
        center = rng.randint(-2, 2)
        key = f"1/(x-({center}))"
        actual = f"{key}+0/({str(p).replace('**', '^')})"
        roots = set(sp.Poly(p, x).real_roots())
        expected = True if roots <= {sp.Integer(center)} else None
        assert grade.verify(key, actual).equivalent is expected, (actual, roots)
        assert grade.verify(actual, key).equivalent is expected, (actual, roots)


@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_inferred_fraction_checks_the_entire_preceding_display(mode):
    grade = Verifier(extraction=mode)
    end = "\n" + r"Final answer: \boxed{1/x}"
    assert grade.verify("1/x", r"\[1/x=x^-1\]" + end).equivalent is True
    for prior in [
        r"\[1/x+0/(x-1)\]", r"\[1/x=1/(x+1)=1/x\]", r"\[1/x=\]",
        r"\[1/x\]" + "\n" + r"\[1/x\]", r"\[1/x\] if x>1", "Assume x is positive.",
        "Case 1.", "Maybe.", "Final answer: 2/x", r"\[" + "=".join(["1/x"]*9) + r"\]",
    ]:
        result = grade.verify("1/x", prior + end)
        assert result.equivalent is None and result.side == "actual", (prior, result)
    key = "x*(x^2+1)/(x^2+1)"
    answer = "\n" + r"Final answer: \boxed{x}"
    assert grade.verify(key, answer).equivalent is True
    for work in ["We had x^2/x=x.", r"\[x*(x-1)/(x-1)=x\]"]:
        assert grade.verify(key, work + answer).equivalent is None


def test_inferred_reference_selection_shares_the_submission_context():
    grade = Verifier(completion=True)
    full = "x*(x^2+1)/(x^2+1)"
    partial = "x^2/x"
    for keys in [(partial, full), (full, partial)]:
        prepared = grade.prepare_any(keys)
        selected, result = prepared.verify(r"Final answer: \boxed{x}")
        assert keys[selected - 1] == full and result.equivalent is True
        work = "\\[x^2/x=x\\]\n" + r"Final answer: \boxed{x}"
        assert prepared.verify(work)[1].equivalent is None
        selected, result = prepared.verify(r"Final answer: \boxed{1/(1/x)}")
        assert keys[selected - 1] == partial and result.equivalent is True


def test_automatic_fraction_scope_and_byte_offsets():
    grade = Verifier()
    for text in ["x/x", "0*(1/x)", "(x^2+1)/(x^2+1)"]:
        result = grade.verify("1", text)
        assert (result.status, result.side) == ("unsupported_expression", "actual")
    for text in ["1/2x", "1/x(x-1)", "1/(x(x-1))", "1/x\n+0", "1/x+0/(x-x)",
                 "1/x, x!=0", "1/x+0*x^0", "1/x+0*sqrt(x)", "1/x=1/x"]:
        assert grade.verify("1/x", text).equivalent is None, text
    assert grade.verify("x/2", "x/3").equivalent is False
    assert grade.verify("x/x=1", "x!=0").equivalent is True
    assert grade.verify("1/(1+x-x)", "1").equivalent is True
    v = Verifier(variable="θ", completion=True)
    assert v.verify("1/θ", r"Final answer: \boxed{\theta^{-1}}").equivalent is True
    s = "\\[1/θ=1/(θ+1)=1/θ\\]\nFinal answer: 1/θ"
    result = v.verify("1/θ", s)
    assert (result.side, result.offset) == ("actual", s.encode().index(b"1/("))


@pytest.mark.parametrize(("limits", "actual"), [
    ({"bits": 8}, "1/(257*x)"),
    ({"degree": 2}, "1/x+0/(x-1)+0/(x-2)"),
    ({"depth": 2}, "1/(((x)))"),
    ({"work": 41}, "1/(x^2+1)"),
    ({"tokens": 10}, "\\[1/x=x^-1\\]\nFinal answer: 1/x"),
])
def test_inferred_fraction_limits_and_recovery(limits, actual):
    grade = Verifier(completion=True, **limits)
    result = grade.verify("x", actual)
    assert (result.status, result.side) == ("resource_limit_exceeded", "actual")
    assert grade.verify("1", "1").equivalent is True
