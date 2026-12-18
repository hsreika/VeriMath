"""Check the meaning supplied by the question across the installed interfaces."""
from fractions import Fraction
import json
import subprocess
import sys

from hypothesis import given, settings, strategies as st
import pytest

from verimath import Verifier, verify
from verimath.trl import make_reward


def test_same_notation_different_answers():
    assert verify("(0,1)", "(0,1)").equivalent is None
    interval = Verifier(answer_type="interval", variable="t")
    point = Verifier(answer_type="tuple")
    assert interval.verify("(0,1)", "0 < t < 1").equivalent is True
    assert interval.verify("(0,1)", "0 < t <= 1").equivalent is False
    assert interval.verify("[1,1]", "t=1").equivalent is True
    assert interval.verify("(1,1)", "∅").equivalent is True
    assert interval.verify(r"\emptyset", "t<t").equivalent is True
    assert interval.verify("(1,0)", "∅").equivalent is None
    assert interval.verify("0", "0").side == "expected"
    assert point.verify("(0,1)", "(1,0)").equivalent is False
    assert point.verify("(0,1)", "0 < x < 1").equivalent is None
    assert point.prepare("(0,1)").compare(interval.prepare("(0,1)")).equivalent is None
    assert Verifier(answer_type="set").verify("(0,1)", "(1,0)").equivalent is None


@settings(derandomize=True, deadline=None, max_examples=30)
@given(st.lists(st.integers(-20, 20), min_size=2, max_size=3))
def test_named_coordinates_preserve_identity_and_order(values):
    ref = Verifier(answer_type="tuple", completion=True).prepare(
        "P(" + ",".join(map(str, values)) + ")")
    for delta in (0, 1):
        entries = ",".join(f"{2*(n + (delta if i == 1 else 0))}/2" for i, n in enumerate(values))
        for answer in (rf"P=\left({entries}\right)",
                       rf"Thus, the coordinates of point \(P\) are \(\boxed{{({entries})}}\)."):
            assert ref.verify(answer).equivalent is (delta == 0)


@pytest.mark.parametrize("kind,wrong", [
    ("tuple", "The interval is"), ("tuple", "The solution set is"),
    ("tuple", "The range of x is"), ("tuple", "The ordered triple is"),
    ("interval", "The ordered pair is"), ("interval", "The coordinates are"),
    ("interval", "The point is"), ("interval", "The vector is"),
    ("interval", "The closed interval is"), ("interval", "The half-open interval is"),
])
def test_explicit_heading_disagrees_with_rubric(kind, wrong):
    v = Verifier(answer_type=kind, completion=True)
    text = wrong + r" \(\boxed{(1,2)}\)."
    for key in ("(1,2)", "(2,3)"):
        result = v.verify(key, text)
        assert result.status == "inconclusive" and result.side == "actual"
        assert result.offset == text.index("(1,2)")


def test_shape_is_supplied_by_the_rubric_and_not_by_the_submission():
    pair = r"The ordered pair is \boxed{(1,2)}."
    line = r"The open interval is \boxed{(1,2)}."
    auto = Verifier(completion=True)
    assert auto.verify("(1,2)", pair).equivalent is None
    assert auto.verify("(1,2)", line).equivalent is None
    assert auto.verify("[1,2)", r"The point is \boxed{[1,2)}.").equivalent is None
    point = Verifier(answer_type="tuple", completion=True)
    assert point.verify("(1,2)", "Start with an interval. " + pair).equivalent is True
    assert point.verify("(2,1)", pair).equivalent is False
    assert point.verify("(1,2)", "The interval is:\nFinal answer: (1,2)").equivalent is None
    interval = Verifier(answer_type="interval", completion=True)
    assert interval.verify("1<x<2", "Plot a point. " + line).equivalent is True
    assert interval.verify("1<=x<2", line).equivalent is False
    assert interval.verify("[1,2)", r"The half-open interval is \boxed{[1,2)}.").equivalent is True
    assert interval.verify("[1,2)", r"The range of the x-coordinate of point P is \boxed{[1,2)}.").equivalent is True
    assert interval.verify("[1,2)", r"Checking the critical point, the solution is \boxed{[1,2)}.").equivalent is True
    assert point.verify("(1,2)", r"Given the interval, the coordinates are \boxed{(1,2)}.").equivalent is True


def test_coordinate_review_and_label_budgets():
    point = Verifier(answer_type="tuple", completion=True).prepare("P(1,2)")
    assert point.verify("P(2,1)").equivalent is False
    for answer in ("(1,2)", "Q(1,2)", "P(1,2,0)", "P(1,)", "P(1,2,3,4)", "P(x,2)",
                   r"The coordinates of Q are \boxed{P(1,2)}.",
                   r"The coordinates of P are \boxed{Q(1,2)}.",
                   "P(2,3).\n" + r"The coordinates of P are \boxed{(1,2)}.",
                   r"If x>0, the coordinates of P are \boxed{(1,2)}.",
                   r"\boxed{P(1,2)} or \boxed{P(2,1)}"):
        assert point.verify(answer).equivalent is None, answer
    assert verify("P(1,2)", "P(1,2)").equivalent is None
    v = Verifier(answer_type="tuple", tokens=6)
    assert v.verify("P(1,2)", "P=(1,2)").status == "resource_limit_exceeded"
    assert v.verify("P(1,2)", "P(1,2)").equivalent is True


@settings(derandomize=True, deadline=None, max_examples=40)
@given(st.lists(st.tuples(st.integers(-20, 20), st.integers(-20, 20)),
                min_size=2, max_size=3))
def test_coordinate_calculation_from_two_points(pairs):
    def coords(values):
        return "(" + ",".join(map(str, values)) + ")"

    left, right = zip(*pairs)
    # Independent component-wise arithmetic, including nonintegral midpoints.
    mid = [Fraction(a+b, 2) for a, b in pairs]
    work = (rf"Given \(A{coords(left)}\) and \(B{coords(right)}\)." + "\n"
            + rf"\[M=\frac{{1}}{{2}}A+\frac{{1}}{{2}}B={coords(mid)}\]" + "\n")
    conclusion = r"Thus, the coordinates of point \(M\) are \(\boxed{%s}\)."
    moved = [mid[0] + 1, *mid[1:]]
    v = Verifier(answer_type="tuple", completion=True)
    actual = work + conclusion % coords(mid)
    assert v.verify("M" + coords(mid), actual).equivalent is True
    assert v.verify("M" + coords(moved), actual).equivalent is False
    assert v.verify("M" + coords(mid), work + conclusion % coords(moved)).equivalent is None


def test_coordinate_calculation_must_be_complete_and_consistent():
    end = "\n" + r"The coordinates of \(Q\) are \boxed{(3,4)}."
    proof = r"\[Q=2(2,3)-(1,2)=(3,4)\]"
    v = Verifier(answer_type="tuple", completion=True)
    ref = v.prepare("Q(3,4)")
    assert ref.verify(proof + end).equivalent is True
    assert ref.verify(r"\[Q=2\left(\frac{1}{2}\right)(3,4)\]" + end).equivalent is True
    assert ref.verify(r"\[Q=-(1,-4)+(4,0)\]" + end).equivalent is True
    for work in (
        r"\[Q=(0,0)\]", r"\[Q=(3,4)\]", r"\[Q=(0,0)+(3,4,5)\]",
        r"\[Q=(2,3)+(1,1)=(3,5)=(3,4)\]", r"\[Q=P+(1,1)\]",
        r"\[Q=Q+(0,0)\]", r"\[Q=2(2,3)-(1,2)+\]", r"\[Q=(3,4)+0(1,1/0)\]",
        r"\(P(2,3)\) and \(P(4,5)\)." + "\n" + r"\[Q=P+(1,1)\]",
        r"\[Q=P+(1,1)\]" + "\n" + r"\[P=(2,3)\]",
        r"\[Q=(2,3)+(1,1)\]" + "\n" + r"\[Q=(0,0)\]",
        r"\(Q\) = (1,2)." + "\n" + proof,
        r"\(Q\ne(3,4)\)." + "\n" + proof,
        r"If x is positive." + "\n" + proof,
        "(i) Find the line.\n(ii) Translate.\n" + proof,
        r"Do not submit the following." + "\n" + proof,
        r"\[R=2(2,3)-(1,2)\]", r"\[Q=(3,4)+(0,0)\] or (2,3).",
        r"\[Q=(3,4)+(0,0)\] + (1,1).",
    ):
        assert ref.verify(work + end).equivalent is None, work
    small = Verifier(answer_type="tuple", completion=True, tokens=20)
    result = small.verify("Q(3,4)", proof + end)
    assert result.status == "resource_limit_exceeded" and result.side == "actual"
    assert result.offset == proof.index("2")


def test_collection_literal_path_keeps_exact_limits_and_expressions():
    for answer_type, left, right in (("tuple", "(", ")"), ("set", "{", "}")):
        for n in (0, 1, 10**19-1, 10**19, 2**80+3):
            v = Verifier(answer_type=answer_type)
            key = f"{left}{n},.50{right}"
            assert v.verify(key, f"{left}{n}+0,1/2{right}").equivalent is True
            assert v.verify(key, f"{left}{n}+1,1/2{right}").equivalent is False
        for limits in ({"depth": 0}, {"bits": 3}, {"work": 1}):
            result = Verifier(answer_type=answer_type, **limits).verify(key, key)
            assert result.status == "resource_limit_exceeded"


def test_finite_set_and_tuple_syntax():
    point = Verifier(answer_type="tuple", extraction="final_line")
    key = point.prepare("(sqrt(8),1/2)")
    assert key.verify(r"Final answer: $\boxed{\left(2\sqrt{2},.5\right)}$.").equivalent is True
    assert key.verify("Final answer: (1/2,sqrt(8))").equivalent is False
    for body in ("(1,)", "()", "(1,2,3)"):
        assert key.verify("Final answer: " + body).equivalent is False
    for body in ("1,2", "[1,2]", "(1)", "(1;2)", "(1,,2)", "(1,2)+(3,4)", "(x,1)"):
        assert key.verify("Final answer: " + body).equivalent is None, body
    v = Verifier(answer_type="set", completion=True)
    ref = v.prepare(r"\left\{\frac{1}{2},\sqrt{8},0\right\}")
    assert ref.verify(r"Final: \boxed{\{2\sqrt{2},-0,.50,1/2\}}.").equivalent is True
    assert ref.compare(v.prepare("{0,.5}")).equivalent is False
    assert v.verify("{}", r"\varnothing").equivalent is True
    assert v.verify("{}", "{0}").equivalent is False
    assert v.verify("{2,2}", "{2}").equivalent is True
    assert ref.verify("{0,1/2} ∪ {sqrt(8)}").equivalent is True
    assert ref.verify("{1,2} ∪ {3}").equivalent is False
    for body in ("", "2", "{1,}", r"\{1,2}", r"\left\{1,2\}", "{1;2}", "{{1},2}",
                 "{1/0,2}", "{x-x,2}", "{1,2} or {3}"):
        assert ref.verify(body).equivalent is None, body
    assert v.verify("{}", "数学\nFinal answer: {1,?}").offset == len("数学\nFinal answer: {1,".encode())


@settings(max_examples=100, deadline=None)
@given(st.lists(st.fractions(min_value=-10, max_value=10, max_denominator=100),
                min_size=2, max_size=10))
def test_collections_match_fraction_and_python_container_equality(values):
    reordered = list(reversed(values))
    altered = [*values[1:], Fraction(25)]  # Outside the generation range.
    for name, container, delimiters in [("tuple", tuple, "()"), ("set", set, "{}")]:
        def render(xs):
            return delimiters[0] + ",".join(map(str, xs)) + delimiters[1]
        grader = Verifier(answer_type=name)
        groups = [reordered, [values[0], *values], altered]
        results = grader.verify_batch([(render(values), render(xs)) for xs in groups])
        assert [r.equivalent for r in results] == [container(values) == container(xs) for xs in groups]


def test_collection_limits_and_row_overrides():
    v = Verifier(answer_type="set")
    assert v.verify("{1}", "{" + ",".join(["1"]*64) + "}").equivalent is True
    bad, good = v.verify_batch([("{1}", "{" + ",".join(["1"]*65) + "}"), ("{1}", "{2}")])
    assert (bad.status, bad.side, good.equivalent) == ("resource_limit_exceeded", "actual", False)
    for limits in (dict(tokens=3), dict(depth=0), dict(work=5)):
        assert Verifier(answer_type="tuple", **limits).verify("(0,1)", "(0,1)").status == "resource_limit_exceeded"
    with pytest.raises(ValueError, match="answer_type"):
        Verifier(answer_type="guess")
    with pytest.raises(ValueError, match="either"):
        Verifier(answer_type="set", choices="AB")
    reward = make_reward(answer_type="tuple", extraction="final_line")
    assert reward(["Final answer: (1,2)", "Final answer: (2,1)", "(1,2)"], ["(1,2)"]*3) == [1.,0.,None]
    cmd = [sys.executable, "-Im", "verimath"]
    assert subprocess.run([*cmd, "--answer-type", "set", "{1,2}", "{2,1}"], capture_output=True).returncode == 0
    rows = [dict(expected="(0,1)", actual="0<t<1"),
            dict(expected="(0,1)", actual="(1,0)", answer_type="tuple"),
            dict(expected=r"\{1,2\}", actual="{2,1}", answer_type="set"),
            dict(expected="B", actual="B", choices="AB"),
            dict(expected="(0,1)", actual="(0,1)", answer_type="auto"),
            dict(expected="1", actual="1", answer_type="set", choices="AB")]
    run = subprocess.run([*cmd, "batch", "--variable", "t", "--answer-type", "interval"],
        input=b"\n".join(json.dumps(row).encode() for row in rows), capture_output=True)
    output = [json.loads(line) for line in run.stdout.splitlines()]
    assert run.returncode == 2 and output[-1]["error"]["code"] == "invalid_record"
    assert [row["result"]["status"] for row in output[:-1]] == [
        "equivalent", "not_equivalent", "equivalent", "equivalent", "unsupported_expression"]
