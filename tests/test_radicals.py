"""Check exact radical arithmetic against a separately constructed SymPy expression."""
from fractions import Fraction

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
    for answer in ("sqrt(x^2)", "sqrt(1+sqrt(2))+1", "1/2sqrt(3)", "x*sqrt(3)",
                   "1/(1+sqrt(2)+sqrt(3))", "x in [0,cbrt(2)]", "cbrt(2)<2"):
        assert verify("0", answer).status == "unsupported_expression"
    for answer in (r"\sqrt[5]{8}", r"\sqrt12", "sqrt(2", "sqrt2"):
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


@settings(max_examples=32, deadline=None, derandomize=True)
@given(st.integers(1, 20), st.integers(1, 20), st.integers(1, 20), st.integers(1, 20))
def test_positive_fourth_roots_by_exact_powering(a, b, c, d):
    left, right = sp.Rational(a, b), sp.Rational(c, d)
    product = rf"(\sqrt[4]{{{left}}}*\sqrt[4]{{{right}}})"
    assert verify(str(left*right), product+"^4").equivalent is True
    assert verify(str(left*right + sp.Rational(1, 101)), product+"^4").equivalent is False
    assert verify(rf"\sqrt[4]{{{left/right}}}", rf"\sqrt[4]{{{left}}}/\sqrt[4]{{{right}}}").equivalent is True


def test_fourth_root_in_existing_rubrics_and_limits():
    root2, root3 = r"\sqrt[4]{2}", r"\sqrt[4]{3}"
    # Cross-multiply a two-term denominator whose squared terms are both irrational.
    reciprocal = f"1/({root2}+{root3})"
    assert verify(reciprocal, f"({root3}-{root2})*(sqrt(3)+sqrt(2))").equivalent is True
    assert verify(f"{root2}+{root3}", r"\sqrt[4]{5}").equivalent is False
    assert verify(f"pi*{root2}", f"1/(1/(pi*{root2}))").equivalent is True
    assert verify("0", f"0/({root2}-{root2})").status == "inconclusive"
    for tol, equal in [("0.01", True), ("0.0001", False)]:
        assert Verifier(abs_tol=tol).verify("1.19", r"\sqrt[4]{2}").equivalent is equal
    assert verify("0", r"sin(pi*\sqrt[4]{2})").equivalent is None
    assert verify("0", r"\sqrt[4]{0*(1/0)}").status == "inconclusive"
    for text in (r"\sqrt[4]{1+sqrt(2)}", r"\sqrt[4]{x}", r"\sqrt[]{16}", r"\sqrt[2+2]{16}",
                 r"\sqrt[4]{\sqrt[4]{2}}", r"\sqrt[4] \boxed{2}."):
        assert Verifier(completion=True).verify("2", text).equivalent is None
    v = Verifier(work=100, completion=True)
    text = "解答\n" + r"\boxed{\sqrt[4]{4294967291}}"
    result = v.verify("1", text)
    assert (result.status, result.side, result.offset) == (
        "resource_limit_exceeded", "actual", text.encode().index(b"\\sqrt"))
    assert v.verify("3/2", r"\sqrt[4]{81/16}").equivalent is True


@settings(max_examples=36, deadline=None, derandomize=True)
@given(st.integers(-32, 32), st.integers(1, 20), st.integers(1, 15), st.integers(1, 15))
def test_signed_cube_roots_by_exact_cubing(a, b, c, d):
    x, y = sp.Rational(a, b), sp.Rational(c, d)
    product = rf"(cbrt({x})*\sqrt[3]{{{y}}})"
    assert verify(str(x*y), product+"^3").equivalent is True
    assert verify(str(x*y + sp.Rational(1, 101)), product+"^3").equivalent is False
    assert verify(rf"\sqrt[3]{{{x/y}}}", f"cbrt({x})/cbrt({y})").equivalent is True
    # SymPy's real_root supplies the signed oracle for perfect rational cubes.
    real_root = sp.real_root(x**3, 3)
    assert verify(str(real_root), f"({x**3})^(1/3)").equivalent is True


@settings(max_examples=64, deadline=None, derandomize=True)
@given(st.sampled_from([6, 12]), st.integers(1, 75), st.integers(1, 75),
       st.integers(1, 75), st.integers(1, 75))
def test_positive_roots_by_exact_powering(index, a, b, c, d):
    x, y = Fraction(a, b), Fraction(c, d)
    left, right = rf"\sqrt[{index}]{{{x}}}", rf"\sqrt[{index}]{{{y}}}"
    product = f"({left}*{right})^{index}"
    assert verify(str(x*y), product).equivalent is True
    assert verify(str(x*y + Fraction(1, 107)), product).equivalent is False
    assert verify(rf"\sqrt[{index}]{{{x/y}}}", f"{left}/{right}").equivalent is True
    # The positive exponents differ by exactly 1/6 or 1/12.
    other = f"sqrt({x})/cbrt({x})" if index == 6 else rf"cbrt({x})/\sqrt[4]{{{x}}}"
    assert verify(other, left).equivalent is True


def test_higher_root_domains_and_reducible_indices():
    v = Verifier(workers=2)
    cases = [
        ("-2", "(-32)^(1/5)"), ("-1/2", "(-128)^(-1/7)"),
        ("-cbrt(2)", r"\sqrt[9]{-8}"), ("2", r"\sqrt[5]{32}"),
        (r"\sqrt[4]{2}", r"\sqrt[8]{4}"), ("sqrt(2)", "32^(1/10)"),
        (r"1/\sqrt[6]{2}", r"\sqrt[18]{1/8}"), ("1/2", "64^(-1/6)"),
        (r"\sqrt[12]{2}", r"\sqrt[60]{32}"), ("0", r"\sqrt[128]{0}"),
        ("1", r"\sqrt[6]{3}*3^{-\frac{1}{6}}"),
    ]
    assert all(r.equivalent is True for r in v.verify_batch(cases))
    assert v.prepare(r"\sqrt[6]{3}").compare(v.prepare("3^(-1/6)")).equivalent is False
    for text in (r"\sqrt[6]{-1}", r"0*\sqrt[12]{-16}", r"\sqrt[8]{-625}",
                 r"\sqrt[6]{-1}^0", "0^(-1/6)", r"1/(\sqrt[12]{64}-sqrt(2))"):
        assert v.verify("0", text).status == "inconclusive", text
    for text in ("2^(1/5)", r"\sqrt[9]{-9}", r"\sqrt[8]{1/3}", r"\sqrt[12]{x^2}",
                 r"\sqrt[6]{x/x}", r"\sqrt[6]{cbrt(2)}", r"\sqrt[129]{1}",
                 r"\sqrt[1]{1}", r"\sqrt[0]{1}", r"\sqrt[6]{1/(1-1)}"):
        assert v.verify("1", text).equivalent is None, text
    assert Verifier(answer_type="complex").verify("-2", "(-32)^(1/5)").equivalent is None
    interval = Verifier(answer_type="interval")
    assert interval.verify("[0,sqrt(2)]", r"[0,\sqrt[12]{64}]").equivalent is True
    assert interval.verify("[0,2]", r"[0,\sqrt[6]{2}]").equivalent is None


def test_higher_root_cost_enclosures_and_boxed_operands():
    for d, near in ((6, "1.12"), (12, "1.06")):
        term = rf"\sqrt[{d}]{{2}}"
        for tolerance in ("0.01", "0.0001"):
            delta = Fraction(tolerance)
            inside = (Fraction(near) - delta)**d <= 2 <= (Fraction(near) + delta)**d
            assert Verifier(abs_tol=str(tolerance)).verify(near, term).equivalent is inside
        hard = "解答\n" + rf"\boxed{{\sqrt[{d}]{{4294967291}}}}"
        result = Verifier(completion=True, work=100).verify("1", hard)
        assert (result.status, result.side, result.offset) == (
            "resource_limit_exceeded", "actual", hard.encode().index(b"\\sqrt"))
        for huge in ("4294967296", "1/4294967296"):
            assert verify("1", rf"\sqrt[{d}]{{{huge}}}").status == "resource_limit_exceeded"
    v = Verifier(completion=True)
    for index in ("sixth", "12th", "twenty-fourth", "n-th"):
        assert v.verify("2", f"The {index} root is " + r"\boxed{2}.").equivalent is True
        for s in (f"Take the {index} root", f"Apply the {index} root to",
                  f"Evaluate the {index} root function at"):
            for key in ("2", "64"):
                assert v.verify(key, s + r" \boxed{64}.").equivalent is None


def test_cubic_reciprocals_and_real_domain():
    assert verify("1/(cbrt(2)-cbrt(3))", "-cbrt(4)-cbrt(6)-cbrt(9)").equivalent is True
    assert verify("1/(cbrt(2)*sqrt(2)*sqrt(sqrt(2)))", "cbrt(4)*sqrt(sqrt(2))/4").equivalent is True
    assert verify("1/(cbrt(2)+sqrt(3))", "(cbrt(4)-cbrt(2)*sqrt(3)+3)/(2+3sqrt(3))").equivalent is True
    assert verify("-1/2", r"(-8)^{\frac{-1}{3}}").equivalent is True
    assert verify("-2", "(-8)^(2/6)").equivalent is True
    assert verify("sqrt(2)", "4^(1/4)").equivalent is True
    assert verify("3", "(-3)^(2/2)").equivalent is False
    assert verify("8/3", "8^1/3").equivalent is True
    for expression in ("0^(-1/3)", "0*cbrt(0/0)", "(-4)^(3/2)", "1/(cbrt(54)-3cbrt(2))",
                       "1^(0/0)"):
        assert verify("0", expression).status == "inconclusive", expression
    for expression in ("x^(1/3)", "sqrt(cbrt(2))+1", "sin(pi*cbrt(2))", "2^(1/5)", "cbrt(2",
                       r"8^{\frac{1+1}{3}}", "8^(1/3/2)", "1/(1+cbrt(2)+cbrt(3))"):
        assert verify("0", expression).equivalent is None, expression
    assert Verifier(abs_tol="0.001").verify("-1.26", "cbrt(-2)").equivalent is True
    assert Verifier(abs_tol="0.00001").verify("-1.26", "cbrt(-2)").equivalent is False
    v = Verifier(work=100, completion=True)
    text = "解答\n" + r"\boxed{\sqrt[3]{4294967291}}"
    res = v.verify("1", text)
    assert (res.status, res.side, res.offset) == (
        "resource_limit_exceeded", "actual", text.encode().index(b"\\sqrt"))
    assert v.verify("-2", "cbrt(-8)").equivalent is True


def test_quadratic_surd_roots_are_principal():
    for root, expected, negative in [
        ("sqrt(5+2*sqrt(6))", "sqrt(3)+sqrt(2)", "-sqrt(3)-sqrt(2)"),
        ("sqrt(5-2*sqrt(6))", "sqrt(3)-sqrt(2)", "sqrt(2)-sqrt(3)"),
        (r"\sqrt{7-4\sqrt{3}}", "2-sqrt(3)", "sqrt(3)-2"),
        ("(3+2*sqrt(2))^(1/2)", "1+sqrt(2)", "-1-sqrt(2)"),
        ("sqrt(5/4-sqrt(6)/2)", "(sqrt(3)-sqrt(2))/2", "(sqrt(2)-sqrt(3))/2"),
        ("sqrt((sqrt(2)-3)^2)", "3-sqrt(2)", "sqrt(2)-3"),
    ]:
        assert verify(expected, root).equivalent is True
        assert verify(root, negative).equivalent is False
        assert Verifier().prepare(root).compare(Verifier().prepare(expected)).equivalent is True

    for bad in ("-5+2*sqrt(6)", "-5-2*sqrt(6)", "1-sqrt(2)", "-1-sqrt(2)"):
        for expr in [f"sqrt({bad})", f"0*sqrt({bad})", f"sqrt({bad})^0"]:
            result = verify("0", expr)
            assert result.status == "inconclusive" and result.side == "actual"

    for unreduced in ("1+sqrt(2)", "-1+sqrt(2)", "3+sqrt(2)", "1+pi",
                        "sqrt(2)+sqrt(3)", "1+cbrt(2)", "1+sqrt(sqrt(2))"):
        assert verify("0", f"sqrt({unreduced})").equivalent is False
        assert verify("0", f"sqrt({unreduced})+1").equivalent is None

    text = "計算\nFinal answer: " + r"\boxed{\sqrt{17+2\sqrt{16*1}}}"
    v = Verifier(completion=True, bits=8)
    assert v.verify("5", text).equivalent is True
    limited = text.replace("16*1", "18")
    verdict = v.verify("5", limited)
    assert (verdict.status, verdict.side, verdict.offset) == (
        "resource_limit_exceeded", "actual", limited.encode().index(b"\\sqrt"))
    assert v.verify("2", r"\boxed{\sqrt{4}}").equivalent is True


@settings(max_examples=60, derandomize=True, deadline=None)
@given(st.integers(1, 24), st.integers(1, 24), st.integers(1, 12), st.booleans())
def test_square_of_two_real_roots_returns_absolute_value(a, b, d, subtract):
    # Construct a square independently. For a difference, compare a and b
    # directly to select the nonnegative branch of the unsquared value.
    a, b = max(a, b), min(a, b)
    sign = "-" if subtract else "+"
    magnitude = f"(sqrt({a}){sign}sqrt({b}))/{d}"
    radicand = f"({a+b}{sign}2*sqrt({a*b}))/{d*d}"
    actual = f"sqrt({radicand})"
    v = Verifier()
    assert v.verify(magnitude, actual).equivalent is True
    assert v.verify(magnitude + "+1/101", actual).equivalent is False
    assert v.verify("-" + magnitude, actual).equivalent is (subtract and a == b)


def test_radical_factorization_preserves_sign_and_component_limits():
    # Check the reduced input on each side of the 32-bit factorization bound.
    for root, power in [("sqrt", 2), ("cbrt", 3)]:
        limit = 2**32 - 1
        for n, d in [(limit, 1), (1, limit), (2*limit, 2), (2, 2*limit)]:
            for sign in ((1, -1) if power == 3 else (1,)):
                value = sp.Rational(sign*n, d)
                expression = f"{root}({sign*n}/{d})^{power}"
                assert verify(str(value), expression).equivalent is True
                assert verify(str(value + 1), expression).equivalent is False
        for large in (2**32, 2**63, 2**127 + 1):
            for expr in (f"{large}", f"1/{large}"):
                result = verify("0", f"{root}({expr})")
                assert result.status == "resource_limit_exceeded"
                assert result.side == "actual"
    for large in (2**32, 2**63, 2**127 + 1):
        assert verify("0", f"cbrt(-{large})").status == "resource_limit_exceeded"
        assert verify("0", f"sqrt(-{large})").status == "inconclusive"


def test_complete_powers_inside_real_principal_roots():
    v = Verifier()
    for base in (Fraction(2), Fraction(2, 3), Fraction(9, 16), Fraction(17, 5)):
        for n in (-43, -40, 41, 42):
            assert max((base**n).numerator.bit_length(), (base**n).denominator.bit_length()) > 32
            # Use the written base for the independent comparison, even
            # when the negative exponent reverses the engine's residual.
            scale = base ** (n // 2)
            key = f"({scale})*sqrt({base if n % 2 else 1})"
            f = rf"\frac{{{base.numerator}}}{{{base.denominator}}}"
            for submitted in [
                f"sqrt(({base})^({n}))",
                rf"\sqrt[2]{{{f}^{{{n}}}}}",
                rf"\sqrt{{\left(({f})^{{{n}}}\right)}}",
                f"sqrt((1+({base - 1}))^({n}))",
            ]:
                assert v.prepare(key).verify(submitted).equivalent is True
                assert v.verify(submitted, key + "+1/100003").equivalent is False
                assert v.verify(submitted, "-" + key).equivalent is False
            if n % 2 == 0:
                assert v.verify(key, f"sqrt((-{base})^({n}))").equivalent is True
            else:
                assert v.verify(key, f"sqrt((-{base})^({n}))").equivalent is None


def test_root_power_is_a_whole_checked_operand_with_a_bounded_residual():
    for text in ("sqrt(4294967296)", "sqrt(4294967297^3)", "sqrt(2^40+0)",
                 "sqrt(4*2^40)", "sqrt(2^40/4)", "sqrt((2^40)+1)", "sqrt(2^40+2^40)"):
        assert verify("1", text).status == "resource_limit_exceeded", text
    for text in ("sqrt((1/0)^40)", "sqrt(0^(-39))", "sqrt(-(2^40))", "sqrt((x/x)^41)"):
        assert verify("1", text).equivalent is None, text
    assert Verifier(answer_type="rational_function").verify("1", "sqrt((x/x)^41)").equivalent is None
    assert Verifier(answer_type="complex").verify("1048576", "sqrt(2^40)").equivalent is None
    assert Verifier(degree=0, bits=41).verify("1048576", "sqrt((-2)^40)").equivalent is True
    actual = "解答\n" + r"Final answer: \boxed{\sqrt{2^{40}}}"
    above = Verifier(bits=40, completion=True).verify("1048576", actual)
    assert (above.status, above.side, above.offset) == (
        "resource_limit_exceeded", "actual", actual.encode().index(b"^"))
    assert Verifier(completion=True).verify("1048576", actual).equivalent is True
    assert verify("1099511627776", "sqrt(2^40)^2").equivalent is True


def test_integral_coefficients_on_unambiguous_grouped_constants():
    for k in (-7, -1, 0, 2, 13):
        for a, b in ((1, 2), (-2, 5), (11, 9)):
            key = f"({k*(a*a+b)})+({2*k*a})*sqrt({b})"
            value = rf"{k} \left({a}+\sqrt{{{b}}}\right)^2"
            assert verify(key, value).equivalent is True
            assert verify(value, key + "+1/97").equivalent is False
        assert verify(f"{2*k}*pi+({k})", f"{k}(2*pi+1)").equivalent is True
    assert verify(r"\frac{9}{2}\sqrt{\frac{3}{2}}", r"2(\frac{3}{2})^{5/2}").equivalent is True
    assert verify(r"\frac{9}{2}\sqrt{\frac{3}{2}}",
                  r"2\left(\dfrac{2}{3}\right)^{-\frac{5}{2}}").equivalent is True
    assert verify("sqrt(2)/2-1/2", r"\frac{1}{2(\sqrt{2}+1)}").equivalent is True
    assert verify("3*(cbrt(5)-1)^4", r"3(\sqrt[3]{5}-1)^4").equivalent is True
    for text in (
        "0.1(6)", "2.0(sqrt(5))", "3(3)", "2(1/2)", r"2(\frac{1}{2})", "(1)(3)",
        "1/3(sqrt(4))", "0(sqrt(-1)+3)", r"0(\frac{0}{1})^{-1}", "0(sqrt(3)+1/0)",
        r"1/2(\frac{3}{4})^{5/2}", "2\n(sqrt(4))", "-\n2(sqrt(4))", "2\\left\n(\\sqrt{4}\\right)",
    ):
        assert verify("4", text).equivalent is None, text
    for value in (r"2\boxed{(\sqrt{5}+1)}", r"\boxed{2}(\sqrt{5}+1)",
                  r"\sqrt{\boxed{2^40}}", r"Do not submit \boxed{2(\sqrt{5}+1)}"):
        assert Verifier(completion=True).verify("2", value).equivalent is None, value


def test_spacing_commands_cannot_hide_an_implicit_product_across_records():
    for kind, key, pattern in [
        ("periodic", "{4+3*k | k in Z}", "{X+3*k | k in Z}"),
        ("tuple_set", "{(4,3)}", "{(X,3)}"),
    ]:
        grade = Verifier(answer_type=kind)
        for space in (r"\quad", r"\qquad", r"\,", r"\;"):
            group = space + r"(\sqrt{4})"
            assert grade.verify(key, pattern.replace("X", "2 " + group)).equivalent is True
            for line in ("\n", "\r\n", "\u2028"):
                text = pattern.replace("X", "2" + line + group)
                assert grade.verify(key, text).equivalent is None, text


def test_implicit_factors_must_share_a_line_but_explicit_products_can_continue():
    for left, right, key in [
        ("2", "x", "2*x"), ("2", r"\sqrt{4}", "4"), ("2", r"\pi", "2*pi"),
        (r"\frac{3}{4}", r"\sqrt{4}", "3/2"), (r"\frac{3}{4}", r"\pi", "3*pi/4"),
        (r"\pi", r"\sqrt{4}", "2*pi"), (r"\pi", r"\pi", "pi^2"),
        (r"\sqrt{4}", r"\pi", "2*pi"), ("2", "(x+1)", "2*x+2"),
    ]:
        grade = Verifier().prepare(key)
        assert grade.verify(left + "\t" + right).equivalent is True
        for gap in ("\n", "\r", "\r\n", "\u0085", "\u2028", "\u2029"):
            text = left + gap + right
            assert grade.verify(text).equivalent is None, text
            assert verify("7", text).equivalent is None
            for op in ("*" + gap, gap + "*", r"\cdot" + gap):
                assert grade.verify(left + op + right).equivalent is True, text
    for gap in ("\u00a0", "\u2009"):
        assert verify("2*x", "2" + gap + "x").equivalent is True
        assert verify("2*pi", "2" + gap + r"\pi").equivalent is True
        assert verify("2*x+2", "2\\left" + gap + "(x+1\\right)").equivalent is True
        assert verify("0", "\\sin\\left" + gap + "(0\\right)").equivalent is True
    assert verify("2*x+2", "2\\left\n(x+1\\right)").equivalent is None
    assert verify("2*x+2", "2\\left(\nx+1\\right)").equivalent is True
    assert verify("x^2-1", "(x+\n1)(x-1)").equivalent is True


def test_skipped_tex_spacing_and_choice_calculations_preserve_line_breaks():
    for rubric, key, text in [
        ("periodic", "{2*k | k in Z}", r"{2@k | k in Z}"),
        ("periodic", "{2+2*k | k in Z}", r"{2@(k+1) | k in Z}"),
        ("tuple_set", "{(3/2,3)}", r"{(\frac{3}{4}@\sqrt{4},3)}"),
        ("tuple_set", "{(pi/2,3)}", r"{(\frac{1}{2}@\pi,3)}"),
    ]:
        grade = Verifier(answer_type=rubric).prepare(key)
        for command in (r"\quad ", r"\qquad ", r"\,", r"\;"):
            assert grade.verify(text.replace("@", command)).equivalent is True
            assert grade.verify(text.replace("@", "\n" + command)).equivalent is None
    grade = Verifier(choices="ABC", completion=True)
    for atom, result in [(r"\pi", r"2\pi"), (r"\sqrt{4}", "4")]:
        conclusion = "\n" + r"The value of \(x\) is \(\boxed{C}\)."
        work = rf"\[x=2@{atom}={result}\]" + conclusion
        assert grade.verify("C", work.replace("@", " ")).equivalent is True
        for key in ("C", "A"):
            assert grade.verify(key, work.replace("@", "\n")).equivalent is None


@settings(max_examples=64, deadline=None, derandomize=True)
@given(st.lists(st.integers(-8, 8), min_size=3, max_size=3),
       st.booleans(), st.integers(1, 7), st.integers(1, 7))
def test_signed_polynomial_roots_against_independent_root_isolation(coefficients, square, n, d):
    x = sp.Symbol("x")
    p = sp.Poly.from_list([-1, *coefficients, -1], x)
    if square:
        p = -p**2
    # Both tails are negative. This polynomial is nonnegative somewhere
    # precisely when exact real-root isolation finds at least one zero.
    expected = True if p.intervals() else None

    def render(poly):
        return str(poly.as_expr()).replace("**", "^")

    a = f"-sqrt({render(p * sp.Rational(n, d)**2)})"
    b = f"(-{n}/{d})*sqrt({render(p)})"
    assert verify(a, b).equivalent is expected
    assert verify(b, a).equivalent is expected
    assert verify(a, f"-({b})").equivalent is None
    assert verify(b, f"-sqrt({render(p * sp.Rational(n, d)**2 + 1)})").equivalent is None


def test_inferred_roots_retain_signs_scales_and_odd_powers():
    pairs = [
        (r"-\sqrt{(x-1)^2}", "-abs(1-x)"),
        ("(x+1)^(3/2)", r"\sqrt{(x+1)^3}"),
        ("(-2*sqrt(x))^3", "-8*sqrt(x^3)"),
        ("sqrt(1-x^2)", "sqrt(4-4*x^2)/2"),
        ("sqrt((x-37)*(371/10-x))", "sqrt(4*(x-37)*(371/10-x))/2"),
        ("sqrt(-(x^2-2)^2)", "2*sqrt(-(x^2-2)^2/4)"),
    ]
    grade = Verifier()
    assert all(r.equivalent is True for r in grade.verify_batch(pairs))
    for left, right in pairs:
        assert grade.prepare(left).compare(grade.prepare(right)).equivalent is True
    assert Verifier(variable="θ").verify(r"\sqrt{4*\theta}", "2*sqrt(θ)").equivalent is True
    assert Verifier(answer_type="rational_function").verify("sqrt(x)", "sqrt(x)").equivalent is None


def test_root_identity_does_not_drop_factors_holes_or_undefined_inputs():
    grade = Verifier()
    for actual in [
        "sqrt(x^2)", "abs(-x)", "-sqrt(x)", "sqrt(-x)", "sqrt(x+1)",
        "sqrt(x)*sqrt(x)", "sqrt(x)/sqrt(x)", "sqrt(x)^2", "sqrt(x)^0",
        "sqrt(x)+1", "sqrt(sqrt(x))", "sqrt(x)/0", "0*sqrt(x)",
        "sqrt(x+0/(x-1))", "(x/x)*sqrt(x)", "sqrt(x)/((x-1)/(x-1))",
        "sqrt(x)*0^0", "x^0*sqrt(x)", "sqrt(x*0^0)", "sqrt(x+\n1)",
    ]:
        assert grade.verify("sqrt(x)", actual).equivalent is None, actual
    assert grade.verify("0", "0*sqrt(x)").equivalent is None
    assert grade.verify("x", "sqrt(x)^2").equivalent is None
    assert grade.verify("1", "sqrt(x)^0").equivalent is None
    for text, options in [("16*sqrt(x)", {"bits": 8}), ("sqrt(x)/16", {"bits": 8}),
                          ("sqrt(x)^4294967295", {"degree": 32})]:
        result = Verifier(**options).verify("sqrt(x)", text)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual")


def test_root_identity_needs_an_independent_unconditional_conclusion():
    answer = r"Final answer: \boxed{\sqrt{(x-1)^2}}"
    for mode in ("completion", "final_line"):
        ref = Verifier(extraction=mode).prepare("abs(x-1)")
        assert ref.verify(answer).equivalent is True
        for prior in ("For x>=1.", "Answer: sqrt(x+1)", "We need x≠1.", r"\[x>1\]"):
            assert ref.verify(prior + "\n" + answer).equivalent is None
    ref = Verifier(completion=True).prepare("abs(x-1)")
    assert ref.verify("<think>For x>=1.</think>\n" + answer).equivalent is True
    for text in [answer + " if x>1.", answer + " cm", answer + "+1",
                 answer.replace(r"\boxed", r"2\boxed"), answer + r" or \boxed{x+1}"]:
        assert ref.verify(text).equivalent is None


def test_closed_roots_are_compared_by_real_sign_and_square():
    v = Verifier()
    for left, right in [
        ("sqrt(1+sqrt(2))", "1/sqrt(sqrt(2)-1)"),
        (r"\sqrt{2+2\sqrt{2}}", "sqrt(2)*sqrt(1+sqrt(2))"),
        ("(1+sqrt(2))^(-1/2)", "sqrt(sqrt(2)-1)"),
        ("(1+sqrt(2))^(3/2)", "sqrt(7+5*sqrt(2))"),
        ("sqrt(1+sqrt(2))*sqrt(sqrt(2)-1)", "1"),
        ("sqrt((sqrt(2)+sqrt(3)-sqrt(5))^2)", "sqrt(2)+sqrt(3)-sqrt(5)"),
        ("sqrt((sqrt(2)+sqrt(3)-4)^2)", "4-sqrt(2)-sqrt(3)"),
        ("sqrt(cbrt(2))", "2^(1/6)"),
        ("sqrt(pi-3)", "sqrt(4*pi-12)/2"),
    ]:
        a, b = v.prepare(left), v.prepare(right)
        assert a.compare(b).equivalent is True, left
        assert b.verify(left).equivalent is True, right
        assert a.verify(f"-({right})").equivalent is False, right
    assert verify("sqrt(2+sqrt(2))", "sqrt(2-sqrt(2))").equivalent is False
    assert verify("sqrt(1+sqrt(2))", "0").equivalent is False
    assert verify("0", "-(0*sqrt(1+sqrt(2)))").equivalent is True


@settings(max_examples=60, deadline=None, derandomize=True)
@given(st.sampled_from([2, 3, 5, 7, 11]), st.integers(1, 12), st.integers(1, 8),
       st.integers(1, 9), st.integers(1, 8), st.booleans())
def test_products_of_two_outer_roots_use_independent_quadratic_arithmetic(d, a, b, c, e, minus):
    # Both radicands are positive. Multiply directly in Q(sqrt(d)).
    first, second = f"sqrt({a}+{b}*sqrt({d}))", f"sqrt({c}+{e}*sqrt({d}))"
    rational, radical = a*c + b*e*d, a*e + b*c
    sign = "-" if minus else ""
    key = Verifier().prepare(f"{sign}{first}*{second}")
    assert key.verify(f"{sign}sqrt({rational}+{radical}*sqrt({d}))").equivalent is True
    assert key.verify(f"{sign}sqrt({rational+1}+{radical}*sqrt({d}))").equivalent is False
    assert key.verify(f"-({sign}sqrt({rational}+{radical}*sqrt({d})))").equivalent is False


def test_outer_root_never_hides_a_singularity_or_an_unverified_domain():
    r = "sqrt(1+sqrt(2))"
    for invalid in [
        "sqrt(3-pi)", "sqrt(1-sqrt(2))", "sqrt(-1-sqrt(2)-sqrt(3))",
        "sqrt(-1+cbrt(1/2))", "sqrt(1/(pi-pi)+sqrt(2))",
        f"1/(0*{r})", f"{r}/(sqrt(2)-sqrt(2))", f"{r}*0^0", "sqrt(0^0+sqrt(2))",
        f"(0*{r})^0",
    ]:
        assert verify("0", f"0*({invalid})").equivalent is None, invalid
    for outside in [
        f"{r}+1", f"{r}-{r}", f"sqrt({r})", f"sqrt(x-x+1+sqrt(2))",
        f"sin({r})", f"x*{r}", f"x<{r}", f"{r}=1",
    ]:
        assert verify(outside, outside).equivalent is None, outside
    assert Verifier(abs_tol=".001").verify("1.554", r).equivalent is None
    assert Verifier(answer_type="tuple").verify(f"({r},1)", f"({r},1)").equivalent is None
    assert Verifier(answer_type="complex").verify("1", r).equivalent is None
    assert Verifier(answer_type="set").verify("{1}", "{"+r+"}").equivalent is None


def test_compare_outer_root_only_to_closed_reals_even_after_polynomial_reduction():
    v = Verifier()
    # A formal polynomial can become constant without being a closed
    # numerical expression. Do not use that convention in a root proof.
    real = "sqrt(pi)*sqrt(pi)"
    for ordinary in [
        "pi*0^0", "pi*((2-2)^0)", "pi*(x-x)^0", "pi*(x^0)", "pi + (x-x)",
        "sqrt(0^0+1)", "0^0", "x-x+1",
    ]:
        key = v.prepare(ordinary)
        root = v.prepare(real)
        assert root.compare(key).equivalent is None, ordinary
        assert key.compare(root).equivalent is None, ordinary
        assert root.verify(ordinary).equivalent is None, ordinary
        assert key.verify(real).equivalent is None, ordinary
        assert v.verify(real, ordinary).equivalent is None, ordinary
        assert v.verify(ordinary, real).equivalent is None, ordinary
    assert v.verify("1", "0^0").equivalent is True
    assert v.verify(real, "pi*(2^0)").equivalent is True
    assert v.verify("pi", real).equivalent is True


def test_signed_root_comparisons_recheck_limits_and_scalar_history():
    v = Verifier()
    tiny = Verifier(bits=8)
    root = "sqrt(1+sqrt(2))"
    for a, b in [(root, "1000"), ("-1", "sqrt(513+sqrt(2))"), (root, "sqrt(513+sqrt(2))")]:
        r = tiny.prepare(a).compare(v.prepare(b))
        assert (r.side, r.status) == ("comparison", "resource_limit_exceeded")
    small = Verifier(degree=1).prepare("sqrt(pi)")
    assert small.compare(v.prepare("sqrt(pi^3)")).status == "resource_limit_exceeded"
    assert tiny.verify("0", "sqrt(17+sqrt(2))").status == "resource_limit_exceeded"
    assert tiny.verify("1", "sqrt(pi)/sqrt(pi)").equivalent is True
    grade = Verifier(completion=True)
    box = r"Final answer: \boxed{\sqrt{1+\sqrt{2}}}."
    assert grade.verify(root, box).equivalent is True
    assert grade.verify(root, "Result: 1\n"+box).equivalent is None
    assert grade.verify(root, "The final answer is 1.\n"+box).equivalent is None
    assert grade.verify(root, r"Final answer: \sqrt{\boxed{1+\sqrt{2}}}").equivalent is None
    assert grade.verify(root, "<think>Result: 1</think>"+box).equivalent is True
