"""Independent-name predicate inference keeps real domains and original roles."""
from verimath import Verifier


def test_named_polynomial_relations_compare_complete_solution_sets():
    grade = Verifier(workers=2)
    examples = [
        ("t=2", "3*t+1=7"),
        ("t=2", "(t-2)^2=0"),
        ("t=0", "t^3=0"),
        ("n+1=4", "n=3"),
        ("t=2*t+1", "t=-1"),
        ("t=t/2+1", "t=2"),
        ("t=t", "t-t=0"),
        ("t=t+1", "2*t-2*t=1"),
        ("t=2*t^2", "(t*2-1)*t=0"),
        (r"t=2\times3", "2*t=12"),
        ("n=1-n", "n=1/2"),
        ("t^2=4", "(t-2)*(t+2)=0"),
        ("t^2<4", "(t+2)*(t-2)<0"),
        ("t<=2", "3*t+2<=8"),
        ("t>0", "t<2*t+1-1"),
        ("t>0", "1<2*t+1"),
        ("t<2", "-3*t>-6"),
        ("t!=2", "t-2!=0"),
        ("1<t<=4", "3<2*t+1<=9"),
        ("t/2=3/2", r"\frac{t}{2}=\frac{3}{2}"),
        ("t=6", "t/(t-t+2)=3"),
        ("t-t=0", "3*t-3*t=0"),
        ("t-t=1", "2*t-2*t=1"),
        ("θ+1=2", r"\theta=1"),
        (r"\alpha^2\geq1", "α^2-1>=0"),
        (r"\varphi=2", "φ+1=3"),
        (r"\phi=2", "ϕ+1=3"),
    ]
    for key, actual in examples:
        assert grade.verify(key, actual).equivalent is True, (key, actual)
        assert grade.verify(actual, key).equivalent is True, (key, actual)
        assert grade.prepare(key).compare(grade.prepare(actual)).equivalent is True


def test_named_implicit_predicates_confirm_only_exact_identical_sets():
    grade = Verifier()
    # The irreducible cubic cannot use a rational or quadratic endpoint.
    # Scaling by a nonzero constant preserves its zeros; a strictly
    # positive factor preserves all signs of its residual.
    assert grade.verify("t^3-t-1=0", "-7*(t^3-t-1)=0").equivalent is True
    assert grade.verify("t^3-t-1<0", "(t^3-t-1)*(t^2+2)<0").equivalent is True
    assert grade.verify("t^3-t-1<0", "-2*(t^3-t-1)>0").equivalent is True
    assert grade.verify("t^3-t-1<0", "t^3-t-1<=0").equivalent is None
    assert grade.verify("t^3-t-1=0", "u^3-u-1=0").equivalent is None
    assert grade.verify("t^3-t-1=0", "t^3-t-2=0").equivalent is None


def test_automatic_names_and_real_domains_are_not_inferred_from_the_key():
    grade = Verifier()
    for key, actual in [
        ("t=2","t^2=4"), ("t=2","t^2<=4"), ("t=2","t!=0"),
        ("t=2","t^2<9"), ("u=2","3*t=6"), ("t=2","0*t=0"),
        ("t=2", "2"), ("t=2", "u=2"), ("t=2", "x=2"),
        ("t=2", "t=3"), ("t=2", "t>=2"),
        ("t^2=4", "t^2=9"), ("t<2", "t<=2"),
        ("t-t=0", "u-u=0"), ("t^2=4", "{-2,2}"),
        ("t^2=4", "t^2+u-u=4"), ("t^2=4", "tu=4"),
        ("t=2", "t(2)=4"), ("t^2+t=2", "t(t+1)=2"),
        ("t^2+t=2", r"t\left(t+1\right)=2"),
        ("t=2", "t_1=2"), ("θ=1", r"\thetan=1"),
        ("φ=2", r"\phi=2"), ("ϕ=2", r"\varphi=2"),
        ("t=2", "t=2 kg"), ("m^2=4", "m^2=4"),
        ("Ω^2=4", "Ω^2=4"), ("t^2=4", "t^2=4=4"),
        ("t^2=4", "-2<t^2>4"),
        ("t^2>=0", "t/t=1"),
        ("t=1", "((t-1)*(t+1))/(t-1)=2"),
        ("t^2=4", "(t^2-4)/(t-2)=0"),
        ("t!=0", "0/(t-t)=0"),
        ("t=1", "t^0=1"),
        ("t=2", "t=1/0"),
    ]:
        assert grade.verify(key, actual).equivalent is None, (key, actual)


def test_named_relation_extraction_requires_an_independent_unconditional_result():
    for mode in ("completion", "final_line"):
        grade = Verifier(extraction=mode)
        answer = r"Final answer: \boxed{t^2=4}"
        assert grade.verify("t^2=4", answer).equivalent is True
        assert grade.verify("t^2=4", "<think>t=7</think>\n" + answer).equivalent is True
        for prior in ("Assume t>0.", "Let t=2.", "Given t is an integer.",
                      r"\[t^2=9\]", "Answer: t=3.", "Case 1.",
                      "Do not submit this.", r"Exclude t=2."):
            result = grade.verify("t^2=4", prior + "\n" + answer)
            assert result.equivalent is None and result.side == "actual", prior
        assert grade.verify("3*t=6", r"Final answer: \boxed{t=2}").equivalent is True
        assert grade.verify("3*t=6", "\\[3t=9\\]\n" + r"Final answer: \boxed{t=2}").equivalent is None
        greek = r"Final answer: \boxed{\theta^2=4}"
        assert grade.verify("θ^2=4", greek).equivalent is True
        for prior in (r"Given \theta>0.", "θ is an integer.", r"\[\theta=2\]"):
            assert grade.verify("θ^2=4", prior + "\n" + greek).equivalent is None


def test_inferred_comparisons_keep_denominator_holes_and_signs():
    grade = Verifier()
    pairs = [
        ("t/(t-1)>0", "t*(t-1)>0"),
        ("(t+1)/(t-1) < 0", "-1<t<1"),
        ("t/t=1", "t!=0"),
        ("(t^2-1)/(t-1)=t+1", "t!=1"),
        (r"\frac{\alpha^2-4}{\alpha-2}=0", "α=-2"),
        ("n=3", "1/(n-2)=1"),
        ("t!=2", "0*(1/(t-2))=0"),
        ("t!=0", "1/(1/t)=t"),
        ("1/(t-2)^2>0", "(t-2)^2>0"),
        ("(t-2)/(t-2)=1", "t+0/(t-2)=t"),
        ("0<1/t<=1", "t>=1"),
        ("-1<1/t<1", "t^2>1"),
    ]
    for left, right in pairs:
        for a, b in ((left, right), (right, left)):
            assert grade.verify(a, b).equivalent is True, (a, b)
            assert grade.prepare(a).compare(grade.prepare(b)).equivalent is True

    for left, right in [
        ("t/t=1", "t=t"),
        ("t=1", "(t^2-1)/(t-1)=2"),
        ("t+0/(t-1)=t", "t=t"),
        ("t/t=1", "n/n=1"),
        ("t/(t-1)>=0", "t*(t-1)>=0"),
        ("t/(t-1)>0", "t>0"),
        ("1/(1/t)=t", "t*t>=0"),
        ("(t-1)/(t-1)=1", "(t+1)/(t+1)=1"),
        ("1/(t-t)=1", "1/(t-t)=1"),
        ("(t^2-4)/(t-2)=0", "t=2"),
        ("1/t=2", "t=1/2 kg"),
        ("1/t=2", "1/t=2=2"),
    ]:
        assert grade.verify(left, right).equivalent is None, (left, right)


def test_removed_factors_preserve_a_solution_set_only_outside_it():
    from itertools import product
    from operator import eq, ge, gt, le, lt, ne

    grade = Verifier()
    # The cancelled form removes precisely c unless c is already a pole.
    # At c != b, the sign of (c-a)/(c-b) is the sign of (c-a)*(c-b).
    for a, b, c in product(range(-2, 3), repeat=3):
        for op, holds in [("=", eq), ("!=", ne), ("<", lt), ("<=", le), (">", gt), (">=", ge)]:
            original = f"(t-({a}))/(t-({b})){op}0"
            extra_hole = f"((t-({a}))*(t-({c})))/((t-({b}))*(t-({c}))){op}0"
            same = c == b or not holds((c - a) * (c - b), 0)
            verdict = grade.verify(original, extra_hole)
            assert verdict.equivalent is (True if same else None), (original, extra_hole)


def test_named_relation_limits_share_the_submission_budget():
    for options, actual in [
        ({"degree": 1}, "t^2=4"),
        ({"bits": 16}, "t+100000=100002"),
        ({"tokens": 4}, "t+2=4"),
        ({"depth": 1}, "((t+1))=3"),
    ]:
        verdict = Verifier(**options).verify("t=2", actual)
        assert (verdict.status, verdict.side) == ("resource_limit_exceeded", "actual")
