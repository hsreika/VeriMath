"""Check the native boundary sweep against independently constructed SymPy sets."""
from fractions import Fraction

from hypothesis import given, settings, strategies as st
import pytest
import sympy as sp
from verimath import Verifier, verify


@settings(derandomize=True, deadline=None, max_examples=100)
@given(st.integers(-100, 100), st.integers(1, 20), st.booleans())
def test_auto_open_infinite_pair_requires_exact_endpoint_agreement(n, d, lower):
    def pair(boundary):
        return f"({boundary},+inf)" if lower else f"(-∞,{boundary})"
    key = pair(Fraction(n, d))
    same = pair(rf"\frac{{{n*3}}}{{{d*3}}}")
    other = pair(Fraction(n+1, d))
    assert verify(key, same).equivalent is True
    assert verify(key, other).equivalent is None
    assert Verifier(answer_type="interval").verify(key, other).equivalent is False


def test_auto_unbounded_does_not_infer_a_predicate_or_choose_one_case():
    key = r"\left(-\infty,\sqrt{2}/2\right)"
    answer = "(-∞,sqrt(8)/4)"
    v = Verifier(completion=True)
    assert v.verify(key, "Work.\nThus, the solution set is " + rf"\(\boxed{{{answer}}}\).").equivalent is True
    for prefix in ["Only if x>0.\n", "Case two.\n", "The answer is (1,2).\n",
                   "Earlier (-∞,0).\n", "Discard this.\n", "Assuming x>0.\n"]:
        assert v.verify(key, prefix + "Final answer: " + answer).equivalent is None
    for other in ["x<sqrt(2)/2", "(-inf,sqrt(2)/2]", "(0,1)", "(inf,2)", "(-inf,x-x)", "(-inf,0,1)"]:
        assert verify(key, other).equivalent is None
    assert verify("(1,2)", "(1,2)").equivalent is None
    assert Verifier(tokens=3).verify(key, answer).status == "resource_limit_exceeded"


@settings(derandomize=True, deadline=None, max_examples=50)
@given(st.integers(-20, 20), st.integers(1, 12), st.booleans(), st.booleans())
def test_parameter_ranges_preserve_each_endpoint(n, d, left, right):
    low, high = Fraction(n, d), Fraction(n+1, d)
    key = f"{low} {'<=' if left else '<'} a {'<=' if right else '<'} {high}"
    reverse = f"{high} {'>=' if right else '>'} a {'>=' if left else '>'} {low}"
    reference = sp.Interval(sp.Rational(low), sp.Rational(high), left_open=not left, right_open=not right)
    v = Verifier(completion=True).prepare(key)
    assert v.verify(reverse).equivalent is True
    for l, r in [(left, right), (not left, right), (left, not right)]:
        submitted = sp.Interval(sp.Rational(low), sp.Rational(high), left_open=not l, right_open=not r)
        bounds = ("[" if l else "(") + f"{low},{high}" + ("]" if r else ")")
        expected = True if reference == submitted else None
        assert v.verify(r"a\in" + bounds).equivalent is expected
        assert v.verify(r"The range of \(a\) is \boxed{" + bounds + "}.").equivalent is expected
        heading = r"The range of real values for \(a\) is \boxed{" + bounds + "}."
        assert v.verify(heading).equivalent is expected
        assert v.verify(r"\[" + reverse + "\\]\n" + heading).equivalent is expected
        assert v.verify(r"The range of \(b\) is \boxed{" + bounds + "}.").equivalent is None
        assert v.verify(bounds).equivalent is None


@pytest.mark.parametrize("subject", [
    "the range of", "the range of values for", "the range of real values for",
    "the range of real values of", "the range of the real number",
])
def test_parameter_heading_refers_to_the_same_solved_set(subject):
    grade = Verifier(completion=True)
    title = subject + r" \(a\) is "
    end = title + r"\boxed{(3,\infty)}."
    solved = "\\[3<a\\]\n"
    assert grade.verify("a>3", end).equivalent is True
    assert grade.verify("a>3", solved + end).equivalent is True
    assert grade.verify("a>3", r"At \(x = a\), rearrange." + "\n" + solved + end).equivalent is True
    assert grade.verify("b>3", end).equivalent is None
    assert grade.verify("a>=3", end).equivalent is None
    for prior in [
        "4<a.", "4>a", "4=a.", r"\(4 = a\).", r"\(2x=a\).", r"\(e=a\).",
        "Option C.", "I guessed.", "The value is 4.", "The domain is empty.",
        "The intervals are empty.", "A subrange is excluded.", "A range was rejected.",
        "I don't know.", "Use B.", "This is invalid.", "I am unsure.",
    ]:
        text = prior + "\n" + solved + end
        assert grade.verify("a>3", text).equivalent is None, text
        assert grade.verify("(3,inf)", text).equivalent is None, text
    for prior in ["This is invalid.", "I guessed.", "Option C.", "The value is 4."]:
        assert grade.verify("(3,inf)", prior + "\n" + end).equivalent is None


def test_solved_range_requires_a_complete_consistent_bound():
    v = Verifier(completion=True)
    answer = r"The range of the real number \(m\) is \boxed{(-\infty,5)}."
    proof = r"\[5-m>0 \implies m<5\]" + "\n"
    assert v.verify("m<5", proof + answer).equivalent is True
    assert v.verify("m<5", r"m \in (-\infty,10/2)").equivalent is True
    for text in [r"\[m\le 5\]" + "\n" + answer, "If x is positive.\n" + proof + answer,
                 r"\[m>1\]" + "\n" + proof + answer,
                 r"\[1<m\]" + "\n" + proof + answer,
                 "(II) Report the range.\n" + proof + answer,
                 "Do not use the following.\n" + proof + answer,
                 proof + answer.replace("5", "6"), proof + answer.replace("m", "k"),
                 "m<5<6", "m<5m", "m>1<5", "m<5 or m>6", "m<1/0", "m<5 cm", "x<5"]:
        assert v.verify("m<5", text).equivalent is None, text
    assert Verifier(completion=True, tokens=8).verify("m<5", proof + answer).status == "resource_limit_exceeded"
    assert Verifier(variable="t").verify("a<1", "a<1").equivalent is None
    assert v.verify("a<1", "a<=1").equivalent is None
    named = r"The range of \(a\) is \boxed{[2,\infty)}."
    assert v.verify("x>=2", named).equivalent is None
    assert v.verify("x>=3", named).equivalent is None
    assert v.verify("[2,inf)", named).equivalent is True
    assert v.verify("a>=2", named).equivalent is True
    assert Verifier(variable="a").verify("a<1", "a<=1").equivalent is False


@st.composite
def intervals(draw):
    values = st.fractions(min_value=-5, max_value=5, max_denominator=5)
    a, b = sorted((draw(values), draw(values)))
    lo = draw(st.sampled_from([a, None]))
    hi = draw(st.sampled_from([b, None]))
    return lo, hi, lo is not None and draw(st.booleans()), hi is not None and draw(st.booleans())


def source(parts):
    def interval(part):
        lo, hi, lower_closed, upper_closed = part
        return ("[" if lower_closed else "(") + (str(lo) if lo is not None else "-∞") + "," + (
            str(hi) if hi is not None else "∞") + ("]" if upper_closed else ")")
    return "x in " + " ∪ ".join(interval(part) for part in parts)


def solution(parts):
    return sp.Union(*(sp.Interval(-sp.oo if lo is None else sp.Rational(lo),
                                  sp.oo if hi is None else sp.Rational(hi),
                                  left_open=not lc, right_open=not uc) for lo, hi, lc, uc in parts))


unions = st.lists(intervals(), min_size=1, max_size=5)


@settings(derandomize=True, max_examples=350, deadline=None)
@given(unions, unions)
def test_exact_union_and_set_identity(left, right):
    assert verify(source(left), source(right)).equivalent is (solution(left) == solution(right))
    reordered = list(reversed(left)) + left[:1]
    assert verify(source(left), source(reordered)).equivalent is True


@settings(derandomize=True, max_examples=180, deadline=None)
@given(st.integers(-8, 8), st.integers(0, 8), st.booleans(), st.booleans())
def test_interval_vs_independently_solved_absolute_relation(center, radius, outside, closed):
    op = (">=" if closed else ">") if outside else ("<=" if closed else "<")
    expr = f"|x-({center})|{op}{radius}"
    lo, hi = Fraction(center-radius), Fraction(center+radius)
    parts = [(None, lo, False, closed), (hi, None, closed, False)] if outside else [(lo, hi, closed, closed)]
    assert verify(expr, source(parts)).equivalent is True
    # The boundary point is always added or removed when strictness changes,
    # including radius zero.
    inverse = {">=": ">", ">": ">=", "<=": "<", "<": "<="}
    assert verify(f"|x-({center})|{inverse[op]}{radius}", source(parts)).equivalent is False


@pytest.mark.parametrize(("candidate", "status"), [
    ("x in [2,1]", "inconclusive"),
    ("x in [-inf,2]", "parse_failure"),
    ("x in (+inf,2)", "parse_failure"),
    ("x in (2,-inf)", "parse_failure"),
    ("x in [0,1] ∪", "parse_failure"),
    ("x in [0,x]", "unsupported_expression"),
    ("x in [0,1/0]", "inconclusive"),
    ("x in [0,1,2]", "parse_failure"),
    (r"x in \left[0,1)", "parse_failure"),
    (r"x in [0,1\right)", "parse_failure"),
    ("[0,1] + [1,2]", "unsupported_expression"),
])
def test_interval_failures(candidate, status):
    result = verify("x<1", candidate)
    assert (result.status, result.side) == (status, "actual")


def test_budget_and_order_across_interval_failures():
    v = Verifier(tokens=20, bits=5)
    batch = [("x=1", "x in [1,1]"), ("x=1", "x in [0,64]"),
             ("x=1", "x in " + " ∪ ".join(["[0,1]"]*5)), ("x<0", "x in (-inf,0)")]
    assert [r.status for r in v.verify_batch(batch)] == [
        "equivalent", "resource_limit_exceeded", "resource_limit_exceeded", "equivalent"]


def test_tex_sized_interval_delimiters():
    assert verify(r"\left[ -\frac{1}{2},0 \right) \cup \left(0,1 \right]",
                  "-1/2<=x<=1").equivalent is False
    assert verify(r"\left[ -\frac{1}{2},0 \right) \cup \left(0,1 \right]",
                  r"[-0.5,0) ∪ (0,1]").equivalent is True
    grader = Verifier()
    assert grader.prepare("x!=0").compare(grader.prepare("(-inf,0) ∪ (0,+inf)")).equivalent is True


def test_named_variable_keeps_identifiers_and_commands_distinct():
    v = Verifier(variable="t", completion=True)
    result = v.verify_batch([("abs(t)<=1", r"t \in [-1,1]"), ("t+1", r"t+\tfrac{2}{2}"),
                             ("t", "tt"), ("t", "x"), ("t", r"\t")])
    assert [r.equivalent for r in result] == [True, True, None, None, None]
    assert v.prepare("t<1").compare(Verifier(variable="t").prepare("t in (-inf,1)")).equivalent
    assert v.prepare("t").compare(Verifier().prepare("x")).status == "inconclusive"
    assert v.verify("3", r"t in \boxed{3}").equivalent is None
    assert Verifier(completion=True).verify("3", r"y \boxed{3}").equivalent is None
    with pytest.raises(ValueError, match="lowercase"):
        Verifier(variable="T")
