"""Compare explicit finite sets with Python sets on a small, repeatable workload."""
from fractions import Fraction

from hypothesis import given, settings, strategies as st

from verimath import Verifier


def literal(values):
    return "{" + ",".join(map(str, values)) + "}"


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
