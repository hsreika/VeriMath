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
        ("a+b", "b-a"), ("a*b", "p*q"), ("a*b", "a*b+c-c"), ("a*b", "a-b"),
        ("a*b", "ab"), ("a*b", "a(b)"), ("a*b", "a b"),
        ("a/b", "a*b/b^2 + 0/a"), ("1/a", "1/b"),
        ("(a+b)/b", "(a+b)*a/(b*a)"), ("a/b", "a/2b"),
        ("a+i", "i+a"), ("m+n", "n+m"), ("a+b", "a\n+b"),
        ("a^0+b", "b+1"), ("n^2", "n^3/n"),
    ]:
        assert v.verify(key, actual).equivalent is None, (key, actual)


def test_binary_addition_identifies_the_parameter_ring_before_cancellation():
    v = Verifier(workers=2)
    for key, answer in [
        ("a+b", "b+a"), ("a−b+c", "c+a-b"), ("(b-a)+c", "(-a)+b+c"),
        ("2a+3b", "a+a+b+b+b"), ("a+b-b", "a-b+b"),
        ("3t+2t-4t+1", "t+1"), ("t+t", "2*t"),
        (r"n \cdot 3", "n+n+n"), ("-n-n", "-2×n"),
        ("a+b+c+f+k+n+p+q", "q+p+n+k+f+c+b+a"),
    ]:
        assert v.verify(key, answer).equivalent is True, (key, answer)
        assert v.prepare(answer).compare(v.prepare(key)).equivalent is True
        assert v.verify(key, answer + "+1").equivalent is None
    for key, text in [
        ("a-b", "a+b"), ("a+b", "a+c"), ("a+b-b", "a+c-c"),
        ("a+b-b", "a"), ("t-t+2", "2"), ("k+k", "3*k"),
        ("+a", "+a"), ("-n", "-n"), ("t(2)", "2*t"),
        ("2m+3s", "3s+2m"), ("e+f", "f+e"), ("k+j", "j+k"),
        ("ab+c", "c+ab"), ("a b+c", "c+a b"), ("a+b", "a+b=1"),
        ("a+b", "a+b, b+a"), ("t+1", "(t^2-1)/(t-1)"),
        ("a+b+c+f+k+n+p+q+r", "r+q+p+n+k+f+c+b+a"),
    ]:
        assert v.verify(key, text).equivalent is None, (key, text)


def test_inferred_addition_checks_visible_history_in_both_extraction_modes():
    for mode in ("completion", "final_line"):
        v = Verifier(extraction=mode)
        end = "\nFinal answer: b+a"
        for prior in ["Given a=1.", "For b>0.", "If a is positive.", "Do not submit this.",
                      r"\[a-b\]", r"\[b+a=a-b\]", r"\[a+b=c+d\]",
                      r"\[\frac{(a+b)*a}{a}\]", r"Answer: \boxed{a-b}."]:
            result = v.verify("a+b", prior + end)
            assert result.equivalent is None and result.side == "actual", (prior, result)
        intro = "<think>Given a=7.</think>\n"
        assert v.verify("a+b", intro + r"\[a+b=b+a\]" + end).equivalent is True
        wrong = intro + r"\[a+b=a-b=b+a\]" + end
        result = v.verify("a+b", wrong)
        assert result.offset == wrong.encode().index(b"a-b")
        assert result.equivalent is None
        text = r"\[a+b=b+a\]" + end
        assert Verifier(extraction=mode, tokens=9).verify("a+b", text).status == "resource_limit_exceeded"
        assert Verifier(extraction=mode, tokens=10).verify("a+b", text).equivalent is True


def test_earlier_expression_claim_in_a_sentence_cannot_be_overwritten():
    for mode in ["completion", "final_line"]:
        v = Verifier(extraction=mode)
        for expression in ["n+n", "a+b", "a*b"]:
            last = "\n" + r"Final answer: \boxed{" + expression + "}"
            assert v.verify(expression, "We proceed." + last).equivalent is True
            for subject in ["general term of the sequence", "simplified expression"]:
                lead = "Work. The " + subject + r" is \(n+2\). We proceed."
                assert v.verify(expression, lead + last).equivalent is None


def test_automatic_algebra_distinguishes_greek_spellings_and_domains():
    v = Verifier()
    identities = [
        (r"\alpha+\beta", "β+α"), ("x+θ", r"\theta+x"),
        ("(α+β)^2", r"\alpha^2+2*\alpha*\beta+\beta^2"),
        (r"\theta+\theta+1", "2θ+1"),
        (r"\frac{\alpha}{a}", "2*α/(2*a)"),
        ("1/(ϕ-a)", r"-1/(a-\phi)"),
        ("1+φ", r"\varphi+1"), ("1+ε", r"\varepsilon+1"),
        ("(2t-3)+(4t+1)", "6t-2"),
    ]
    for left, right in identities:
        assert v.verify(left, right).equivalent is True, (left, right)
        assert v.prepare(right).compare(v.prepare(left)).equivalent is True
        assert v.verify(left, right + "+1").equivalent is None
    for left, right in [
        ("θ+1", r"\vartheta+1"), ("ϕ+1", r"\varphi+1"), ("ε+1", r"\epsilon+1"),
        ("μ+1", "µ+1"), ("ο+1", "o+1"), ("α+β-β", "α+ϕ-ϕ"),
        ("α+1", "(α^2-1)/(α-1)"), ("α+1", "α+1+0/(α-2)"),
        ("α*β", "αβ"), ("α*β", r"\alpha\beta"), ("2*α", r"\alpha2"),
        ("2*θ", r"\theta(2)"), ("2*θ", r"\theta\left(2\right)"),
        ("α β+1", "α β+1"), ("aα+1", "aα+1"), ("αa+1", "αa+1"),
        ("α²+1", "α²+1"), ("α١+1", "α١+1"), ("μm+1", "μm+1"), ("Ω+1", "Ω+1"), ("α", r"\alpha"),
        (r"\alphab+1", r"\alphab+1"),
    ]:
        assert v.verify(left, right).equivalent is None, (left, right)


def test_inferred_greek_names_never_depend_on_an_earlier_assignment():
    for mode in ("completion", "final_line"):
        v = Verifier(extraction=mode)
        last = r"Final answer: \boxed{\alpha+1}"
        assert v.verify("α+1", last).equivalent is True
        for lead in [r"Let \(\alpha=2\).", r"\[α=2\]", "For α positive.", "Given ϕ=1."]:
            text = lead + "\n" + last
            r = v.verify("α+1", text)
            assert r.equivalent is None and r.side == "actual"
            assert r.offset == text.encode().rindex(b"\\alpha")
        assert v.verify("α+1", "<think>α=0</think>" + last).equivalent is True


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


def test_exact_scalar_operations_on_distinct_monomials():
    grade = Verifier(variables="x,y")
    for key, answer in (
        ("0", "0*(x+y)"), ("x/2+y/2", "(x+y)/2"),
        ("1", "((x+y)-(x+y))+1"), ("x*y", "(x*y-3)+3"),
        ("-2*x*y-2", "(x*y+1)*(-2)"), ("-2*x*y-2", "-2*(x*y+1)"),
        ("2*x+3*y+1=0", "-4*x-6*y-2=0"),
    ):
        assert grade.verify(key, answer).equivalent is True
    assert grade.verify("x/2-y/2", "(x+y)/2").equivalent is False
    assert grade.verify("0", "0/(x-x)").equivalent is None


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


def test_every_term_in_a_repeated_symbolic_result_must_match_the_submission():
    grade = Verifier(completion=True, workers=2)
    for key, repeat, wrong in [
        ("2n+3", "3+2*n", "2n+4"),
        ("(n-2)^2", "n^2-4n+4", "n^2+4n+4"),
        ("(a+b)^2", "b^2+2*a*b+a^2", "(a-b)^2"),
        ("(a+b)/b", "(2*b+2*a)/(2*b)", "(a+b)/b+0/a"),
        ("(t+2)/(t+1)", "(2*t+4)/(2*t+2)", "(t+2)/(t+1)+0/(t-1)"),
    ]:
        prepared = grade.prepare(key)
        for left, right in [(r"\[", r"\]"), (r"\(", r"\)"), ("$", "$"), ("$$", "$$")]:
            def show(steps):
                return left + steps + right + "\r\nFinal answer: \\boxed{" + key + "}"

            assert prepared.verify(show(f"{repeat} = {key}")).equivalent is True
            for claim in [wrong, f"{wrong}={key}", f"{key}={wrong}={repeat}",
                          f"{repeat}={wrong}", f"7=3={repeat}", f"{key}=={key}"]:
                text = show(claim)
                assert prepared.verify(text).equivalent is None, text
        earlier = "Work with π.\n\\[\n" + key + " = " + wrong + " = " + key + "\n\\]"
        text = earlier + "\nFinal answer: \\boxed{" + key + "}"
        for result in [prepared.verify(text), grade.verify(key, text), grade.verify(wrong, text)]:
            assert result.equivalent is None and result.side == "actual"
            assert result.offset == text.encode().index(wrong.encode()), (key, result)


def test_repeated_form_preserves_domains_and_inferred_multiplication_rules():
    v = Verifier(completion=True)
    last = "\nFinal answer: " + r"\boxed{t+1}"
    key = v.prepare("t+1")
    assert key.verify(r"\[\frac{(t+1)*(t^2+1)}{t^2+1}\]" + last).equivalent is True
    for step in ["(t^2-1)/(t-1)", "(t+1)+0/(t^2-2)", "t+0^0", "t(1)+1",
                 r"t\left(1\right)+1", "t+9\n-8", "s+1", "t+1..", "t+1=1+t=3", "t+1>0"]:
        assert key.verify(r"\[" + step + r"\]" + last).equivalent is None, step
    fraction = r"\frac{1}{t+1}"
    for power in ["^-1", "^(-1)", "^ {-1}", "^{-1}"]:
        claim = f"{fraction}+0*(t-1){power}={fraction}"
        text = "\\[\n" + claim + "\n\\]\nFinal answer: \\boxed{" + fraction + "}"
        assert v.verify(fraction, text).equivalent is None
    # Declaring a factorization supplies the interpretation of the product.
    form = Verifier(completion=True, answer_type="linear_factorization", variable="n")
    last = "\nFinal answer: " + r"\boxed{n(n-1)}"
    assert form.verify("n^2-n", r"\[n(n-1)=n^2-n\]" + last).equivalent is True
    assert form.verify("n^2-n", r"\[n(n+1)=n^2-n\]" + last).equivalent is None


def test_auxiliary_work_cannot_bind_a_parameter_or_replace_a_displayed_result():
    v = Verifier(completion=True)
    last = "\n\\[\nn+1\n\\]\nFinal answer: \\boxed{n+1}"
    assert v.verify("n+1", r"Expand \(n(n+1)=n^2+n\) first." + last).equivalent is True
    for intro in [r"Use \(n(n-1)=n^2\) here.", r"Use \(n+1=2+2\) here.",
                  r"Use \(n+1=2*n\) here.", r"Start with \(2=n\).", r"Use \(7=3\) here.",
                  r"First \(n\) is positive.", "n is fixed.", "This is a draft.",
                  r"The answer is \(n+2\).", r"\[n+3\]", r"Use \(0*\sqrt{n}\) here.",
                  r"Use \(n^0.5\) here.", "Use n⁻¹.", "All variables are integers.",
                  "5!", "2*", "The result has been withdrawn."]:
        assert v.verify("n+1", intro + last).equivalent is None, intro
    last = "\n\\[\n(a+b)^2\n\\]\nFinal answer: \\boxed{(a+b)^2}"
    proof = r"Expand \(a^{1+1}b^2=(a*b)^2\) first."
    assert v.verify("(a+b)^2", proof + last).equivalent is True
    for intro in [proof.replace("1+1", "1+2"), r"Use \(a+1=b+1\) here.",
                  r"Check \((a-b)^2=(a+b)^2\) here.", r"\[(a-b)^2\]"]:
        assert v.verify("(a+b)^2", intro + last).equivalent is None, intro


def test_symbolic_display_budgets_cover_every_link():
    for key in ["n+1", "n^2", "a/b", "(a+b)^2"]:
        suffix = "\nFinal answer: \\boxed{" + key + "}"
        two = r"\[" + key + "=" + key + r"\]" + suffix
        n = 3 * len(key) + 1
        assert Verifier(completion=True, tokens=n).verify(key, two).equivalent is True
        low = Verifier(completion=True, tokens=n - 1).verify(key, two)
        assert (low.status, low.side) == ("resource_limit_exceeded", "actual")
        for count in (8, 9):
            text = r"\[" + "=".join([key] * count) + r"\]" + suffix
            assert Verifier(completion=True).verify(key, text).equivalent is (True if count == 8 else None)
        name = "n" if "n" in key else "a"
        for options, prefix in [({"degree": 3}, f"{name}^4-{name}^4+"),
                                ({"bits": 12}, "100000-100000+"), ({"depth": 1}, "((1))-1+")]:
            text = r"\[" + prefix + key + r"\]" + suffix
            result = Verifier(completion=True, **options).verify(key, text)
            assert (result.status, result.side) == ("resource_limit_exceeded", "actual")


@settings(max_examples=32, derandomize=True, deadline=None)
@given(st.integers(2, 999_999), st.sampled_from("anpq"))
def test_a_factorial_shorthand_does_not_bind_the_reference(k, name):
    # The factorial never needs to be materialized.
    n = k + 1
    v = Verifier(completion=True)
    key = f"{n}{name}-1"
    given = f"Given that \\({k}! = {name}\\), "
    rewrite = f"write \\({n}!\\) as \\({n} \\cdot {k}! = {n}{name}\\). Combine:"
    last = f"\n\\[\n{key}\n\\]\nFinal answer: \\boxed{{{key}}}"
    assert v.verify(key, given + rewrite + last).equivalent is True
    for invalid in [
        given + "continue.",
        given + given.replace(f"{k}!", f"{k+1}!") + rewrite,
        given + rewrite.replace(f"{n}{name}", f"{n-1}{name}"),
        given + rewrite.replace(f"{n}!", f"{n+2}!"),
        given + rewrite.replace(f"{n} \\cdot", f"{n+1} \\cdot"),
        given + rewrite.replace(f"{k}!", f"{k+1}!"),
        rewrite,
    ]:
        assert v.verify(key, invalid + last).equivalent is None


def test_introductory_operation_checks_both_the_expansion_and_the_named_subject():
    v = Verifier(completion=True)
    last = "\n" + r"The factorization of \(n^2-9\) is \boxed{(n+3)(n-3)}."
    work = r"We expand \((n-3)(n+3)=n^2-9\)."
    key = "(n-3)(n+3)"
    assert v.verify(key, work + last).equivalent is True
    for prior in [work.replace("n+3", "n+4"), work.replace("-9", "-8"),
                  work.replace("We expand", "Do not submit"),
                  work.replace("We expand", "2 *")]:
        assert v.verify(key, prior + last).equivalent is None
    assert v.verify(key, work + last.replace("-9", "-8")).equivalent is None
