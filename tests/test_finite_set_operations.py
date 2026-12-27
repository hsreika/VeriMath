"""Compare explicit finite sets with Python sets on a small, repeatable workload."""
from fractions import Fraction

from hypothesis import given, settings, strategies as st

from verimath import Verifier


def literal(values):
    return "{" + ",".join(map(str, values)) + "}"


@settings(max_examples=30, derandomize=True, deadline=None)
@given(st.lists(st.integers(-12, 12), min_size=2, max_size=8), st.integers(1, 4))
def test_visible_listed_sets_keep_exact_members(values, divisor):
    values = [Fraction(n, divisor) for n in values]
    def display(seq):
        return r"\{" + ",".join(map(str, seq)) + r"\}"
    grade = Verifier()
    ref = grade.prepare(display(values))
    for other in (values[::-1], values + values[:1], values + [99], values[:2]):
        assert ref.verify(display(other)).equivalent is (set(values) == set(other))
    assert ref.verify(display([values[0]])).equivalent is None


def test_visible_sets_share_limits_and_original_offsets():
    grade = Verifier(completion=True)
    ref = grade.prepare(r"\{1,1\}")
    assert ref.verify(r"\{" + ",".join(["1"]*64) + r"\}").equivalent is True
    over = ref.verify(r"\{" + ",".join(["1"]*65) + r"\}")
    assert (over.status, over.side) == ("resource_limit_exceeded", "actual")
    bad = "π is positive.\n" + r"Final answer: \(\boxed{\{1,x\}}\)."
    result = ref.verify(bad)
    assert (result.side, result.offset) == ("actual", bad.encode().rindex(b"x"))
    assert ref.verify(r"\{1,1\}").equivalent is True


@settings(max_examples=24, derandomize=True, deadline=None)
@given(st.lists(st.integers(-6, 6), max_size=8),
       st.lists(st.integers(-6, 6), max_size=8), st.integers(1, 4))
def test_operations_and_finite_filters(first, second, denominator):
    grade = Verifier(answer_type="set")
    a, b = ([Fraction(i, denominator) for i in seq] for seq in (first, second))
    left, right = literal(a), literal(b)
    x, y = set(a), set(b)
    cases = [(left+" ∩ "+right, x & y), (left+" ∪ "+right, x | y), (left+" ∖ "+right, x - y),
             (f"{left} ∖ ({left} ∖ {right})", x & y),
             (f"{{t in ({left} ∪ {right}) | -1<t^2<=4}}",
              {t for t in x | y if -1 < t*t <= 4})]
    for expr, ref in cases:
        grader = Verifier(answer_type="set", variable="t") if "t in" in expr else grade
        key = grader.prepare(expr)
        assert key.verify(literal(sorted(ref))).equivalent is True
        assert key.verify(literal(sorted(ref | {99}))).equivalent is False


@settings(max_examples=48, derandomize=True, deadline=None)
@given(st.lists(st.integers(-12, 12), max_size=15), st.integers(1, 7),
       st.integers(-6, 6), st.integers(3, 9))
def test_finite_polynomial_filters_compare_only_the_supplied_values(numbers, d, a, k):
    grade = Verifier(answer_type="set", variable="t")
    members = [Fraction(n, d) for n in numbers]
    formula = f"-8 < t^{k}+({a})*t <= t^2+4"
    text = f"{{t in {literal(members)} | {formula}}}"
    keep = {t for t in members if -8 < t**k + a*t <= t**2 + 4}
    assert grade.verify(literal(keep), text).equivalent is True
    assert grade.verify(text, literal(keep | {100})).equivalent is False


def test_finite_filters_preserve_exact_irrational_entries():
    grade = Verifier(answer_type="set")
    for domain, condition, result in [
        ("{pi,sqrt(2),2}", "x^2>5", "{pi}"),
        ("{-sqrt(2),sqrt(2),2}", "x^2=2", "{-sqrt(2),sqrt(2)}"),
        ("{1+sqrt(2),1-sqrt(2),1}", "x^2=2*x+1", "{1+sqrt(2),1-sqrt(2)}"),
        ("{pi,sqrt(2),1,2,0}", "0<x<sqrt(2)", "{1}"),
        ("{-pi,-3,0,1,3,pi}", "abs(x)<pi", "{-3,0,1,3}"),
        ("{-1,0,1,2}", "abs(x^3)>2", "{2}"),
        ("{0,1,2,pi}", "x^2<=sqrt(2)", "{0,1}"),
        ("{pi,0,1}", "abs(x^3-2)<pi", "{0,1}"),
        ("{sqrt(2)+sqrt(3),0,1}", "x^4-10*x^2+1=0", "{sqrt(2)+sqrt(3)}"),
        ("{-1,0,1,2}", "x^3=2", "{}"),
        ("({-1,1,2,3} ∖ {1})", "-2<x^3<9", "{-1,2}"),
    ]:
        text = f"{{x in {domain} | {condition}}}"
        assert grade.prepare(text).verify(result).equivalent is True
        assert grade.verify(text, "{5}").equivalent is False


def test_finite_filters_validate_each_condition_and_share_the_limits():
    grade = Verifier(answer_type="set")
    for domain in ("{}", "{0,1}"):
        for condition in (
            "1<0<1/x", "x/0>1", "1<0<y", "x^3=2<", "1<0<x^999",
            "x^3=2<x/x", "pi<x<sqrt(x)", "0>pi<1/0",
        ):
            text = f"{{x in {domain} | {condition}}}"
            assert grade.verify("{}", text).equivalent is None
    text = "{x in {0,1,2} | x^3=2}"
    for limits in ({"tokens": 10}, {"degree": 2}, {"work": 3}):
        small = Verifier(answer_type="set", **limits)
        result = small.verify("{}", text)
        assert result.status == "resource_limit_exceeded"
    repeated = ",".join(["1"]*65)
    text = f"{{x in {{{repeated}}} | x^3=2}}"
    assert grade.verify("{}", text).status == "resource_limit_exceeded"


def test_finite_filters_keep_sign_proofs_under_small_bit_limits():
    grade = Verifier(answer_type="set", bits=8)
    for value, condition in [
        ("100", "x^2>0"),
        ("-1/100", "x^3<0"),
        ("sqrt(2)-99/70", "x<0"),
        ("sqrt(2)-41/29", "x>0"),
    ]:
        operand = f"{{x in {{{value}}} | {condition}}}"
        assert grade.verify(literal([value]), operand).equivalent is True
        assert grade.verify("{}", operand).equivalent is False


def test_late_filter_fault_keeps_original_utf8_offset():
    grade = Verifier(answer_type="set")
    text = "{x in {π,1} | x^3=2<1/x}"
    verdict = grade.verify("{}", text)
    assert (verdict.status, verdict.side) == ("unsupported_expression", "actual")
    assert verdict.offset == text.encode().index(b"/")


def test_limits_free_variables_and_diagnostics():
    grade = Verifier(answer_type="set")
    seq = ",".join(["2"]*32)
    assert grade.verify("{2}", f"{{{seq}}} ∩ {{{seq}}}").equivalent is True
    for options, expr in [({}, f"{{{seq}}} ∪ {{{seq},2}}"),
                          ({"work": 90}, "{1,2,3} ∪ {4,5,6}"),
                          ({"depth": 2}, "((({})))"),
                          ({"bits": 4}, "{x in {2} | 10*x=20}")]:
        v = Verifier(answer_type="set", **options)
        r = v.verify("{}", expr)
        assert (r.status, r.side) == ("resource_limit_exceeded", "actual")
        assert v.verify("{}", "{}").equivalent is True
    expr = "{1} ∪ {2} ∩ {3}"
    assert grade.verify("{1}", expr).offset == len("{1} ∪ {2} ".encode())
    assert Verifier().verify("{1}", "{1} ∩ {1}").equivalent is None
    assert Verifier(answer_type="tuple").verify("(1,2)", "(2,1)").equivalent is False


def test_repeated_operation_result_keeps_combined_budget_and_source_offsets():
    text = "π is positive.\n" + r"The union \(A \cup B\) is \(\{1,2\}\)." + "\n" + r"Final answer: \boxed{\{2,1\}}"
    key = r"\{2,1\}"
    limited = Verifier(completion=True, tokens=9).prepare(key).verify(text)
    assert (limited.status, limited.side, limited.offset) == (
        "resource_limit_exceeded", "actual", text.encode().index(br"\{1,2\}"))
    assert Verifier(completion=True, tokens=10).verify(key, text).equivalent is True
    bad = text.replace(r"\{1,2\}", r"\{0,2\}")
    result = Verifier(completion=True).verify(key, bad)
    assert (result.status, result.side, result.offset) == (
        "inconclusive", "actual", bad.encode().index(br"\{0,2\}"))
