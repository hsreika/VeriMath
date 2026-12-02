"""Exact mixed quantities are signed as a whole and require a declared answer type."""
from fractions import Fraction
import json
import subprocess
import sys

from hypothesis import given, settings, strategies as st

from verimath import Verifier, verify
from verimath.trl import make_reward


def test_field_key_and_signed_values():
    v = Verifier(answer_type="mixed_number", completion=True)
    key = v.prepare(r"21\frac{9}{11}")
    assert key.verify(r"Final answer: \boxed{\dfrac{240}{11}}").equivalent is True
    difference = key.compare(v.prepare("239/11"))
    assert (difference.equivalent, difference.message, difference.witness) == (False, "rational values differ", None)
    assert v.verify("-2 1/3", "-7/3").equivalent is True
    assert v.verify("-2 1/3", "-2+1/3").equivalent is False
    assert v.verify(r"−0\tfrac{2}{4}", "-.5").equivalent is True
    assert v.verify("2\t2/4", "sqrt(25)/2").equivalent is True
    assert verify(r"21\frac{9}{11}", "240/11").equivalent is None
    assert verify("21 9/11", "240/11").equivalent is None


def test_scope_diagnostics_and_limits():
    v = Verifier(answer_type="mixed_number", extraction="final_line")
    prefix = "計算\nFinal answer: "
    for expr in ("x-x+2", "sqrt(2)", "2=2", "(1,2)", "2 (1/2)", "2 1/2 + 3",
                 "2.0 1/2", "2 .1/2", "2 1/2.0", "2 -1/2/3 1/2", r"2\frac{1+1}{3}",
                 r"(2\frac{1}{2})", r"2\dfrac{1}{-3}", "2 0/3"):
        assert v.verify("2", prefix + expr).equivalent is None, expr
    strict = Verifier(answer_type="mixed_number")
    for text in ("2\n1/2", "2\r1/2", "2\u20281/2", "+", "-"):
        assert strict.verify("2", text).equivalent is None
    for text, status, before in [(r"2\frac{3}{2}", "unsupported_expression", r"2\frac{"),
                                 ("2 1/0", "inconclusive", "2 1/")]:
        bad = v.verify("3", prefix + text)
        assert (bad.status, bad.side, bad.offset) == (status, "actual", len((prefix + before).encode()))
    boxed = "\\boxed{  2\n1/2 }"
    assert strict.verify("2", boxed).offset == boxed.index("\n")
    for limits, expr in [({"bits": 4}, "7 1/3"), ({"bits": 4}, "1 1/23"),
                         ({"depth": 1}, r"-1\frac{1}{2}"), ({"tokens": 3}, "1 1/2"),
                         ({"work": 5}, "1 1/2")]:
        assert Verifier(answer_type="mixed_number", **limits).verify(expr, "1").status == "resource_limit_exceeded"


@settings(max_examples=125, deadline=None)
@given(whole=st.integers(0, 1000), d=st.integers(2, 250), seed=st.integers(0, 249),
       negative=st.booleans())
def test_differential_with_fraction(whole, d, seed, negative):
    n = seed % (d - 1) + 1
    sign = "-" if negative else "+"
    value = Fraction(whole * d + n, d) * (-1 if negative else 1)
    key = Verifier(answer_type="mixed_number").prepare(str(value))
    for literal in (f"{sign}{whole} {n}/{d}", rf"{sign}{whole}\dfrac{{{n}}}{{{d}}}"):
        assert key.verify(literal).equivalent is True
    assert key.verify(str(value + Fraction(1, d))).equivalent is False


def test_mixed_rubric_from_jsonl_and_reward():
    answers = [r"Final answer: \boxed{2\frac{1}{2}}", "Final answer: 2.4", "Final answer: 2 3/2"]
    assert make_reward(answer_type="mixed_number")(answers, ["5/2"] * 3) == [1.0, 0.0, None]
    rows = [dict(answer_type="mixed_number", expected="5/2", actual=a) for a in answers]
    run = subprocess.run([sys.executable, "-Im", "verimath", "batch", "--completion"],
                         input="\n".join(map(json.dumps, rows)), capture_output=True, text=True, check=True)
    assert [json.loads(line)["result"]["status"] for line in run.stdout.splitlines()] == [
        "equivalent", "not_equivalent", "unsupported_expression"]
