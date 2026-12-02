"""Exact mixed quantities are signed as a whole and require a declared answer type."""
from fractions import Fraction
import json
import subprocess
import sys

from hypothesis import given, settings, strategies as st

from verimath import Verifier, verify
from verimath.trl import make_reward, make_reward_from_columns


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
    irrational = r"\boxed{   sqrt(2)}"
    assert strict.verify("2", irrational).offset == irrational.index("sqrt")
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
    hours = Verifier(answer_type="mixed_number", unit="min").prepare(str(value * 60))
    assert hours.verify(f"{sign}{whole} {n}/{d} h").equivalent is True
    assert hours.verify(f"{sign}{whole} {n}/{d} min").equivalent is False


def test_mixed_rubric_from_jsonl_and_reward():
    answers = [r"Final answer: \boxed{2\frac{1}{2}}", "Final answer: 2.4", "Final answer: 2 3/2"]
    assert make_reward(answer_type="mixed_number")(answers, ["5/2"] * 3) == [1.0, 0.0, None]
    rows = [dict(answer_type="mixed_number", expected="5/2", actual=a) for a in answers]
    run = subprocess.run([sys.executable, "-Im", "verimath", "batch", "--completion"],
                         input="\n".join(map(json.dumps, rows)), capture_output=True, text=True, check=True)
    assert [json.loads(line)["result"]["status"] for line in run.stdout.splitlines()] == [
        "equivalent", "not_equivalent", "unsupported_expression"]


def test_mixed_quantity_scope_conversion_and_limits():
    key = r"1\frac{3}{4}"
    v = Verifier(unit="h", answer_type="mixed_number", completion=True, require_unit=True)
    p = v.prepare(key)
    assert p.verify(r"Thus the total is \(\boxed{\dfrac{7}{4}}\) hours.").equivalent is True
    assert p.compare(v.prepare("105 min")).equivalent is True
    assert p.compare(Verifier(unit="h", require_unit=True).prepare("7/4")).equivalent is None
    assert p.verify("105 h").equivalent is False
    assert p.verify("1 3/4").status == "inconclusive"
    wrong = p.verify("計算\nFinal answer: 1 3/4 kg")
    assert (wrong.equivalent, wrong.side, wrong.offset) == (False, "actual", len("計算\nFinal answer: 1 3/4 ".encode()))
    assert v.verify("1 3/4 kg", "105 min").side == "expected"
    for bad in ("1 3/4h", "1 + 3/4 h", "1 3/4 h + 5 min", r"\boxed{1 3/4 kg} h", "sqrt(2) h"):
        assert p.verify(bad).equivalent is None, bad
    assert Verifier(unit="h").verify(key, "105 min").equivalent is None
    tol = Verifier(unit="h", answer_type="mixed_number", abs_tol="0.01")
    assert tol.verify("-1 3/4", "-105.6 min").equivalent is True
    assert tol.verify("-1 3/4", "-105.6001 min").equivalent is False
    assert Verifier(answer_type="mixed_number", abs_tol=".01").verify("1 3/4", "1.76").equivalent is True
    assert Verifier(unit="ratio", answer_type="mixed_number").verify(
        "1/3", r"33\frac{1}{3}\%").equivalent is True
    for limits, answer in [({"tokens": 4}, "1 1/2 h"), ({"bits": 7}, "1 1/2 d"),
                           ({"depth": 1}, r"-1\frac{1}{2} s")]:
        assert Verifier(unit="s", answer_type="mixed_number", **limits).verify("1", answer).status == "resource_limit_exceeded"


def test_mixed_unit_overrides_and_reward_columns():
    def grade(flags, records):
        run = subprocess.run([sys.executable, "-Im", "verimath", "batch", *flags],
                             input="\n".join(map(json.dumps, records)), text=True, capture_output=True, check=True)
        return [json.loads(line)["result"]["status"] for line in run.stdout.splitlines()]

    row = dict(expected="1 3/4", actual="105 min")
    assert grade(["--unit", "h"], [{**row, "answer_type": "mixed_number"}, row]) == [
        "equivalent", "unsupported_expression"]
    assert grade(["--answer-type", "mixed_number"], [{**row, "unit": "h"}, row]) == [
        "equivalent", "unsupported_expression"]
    records = [row, {**row, "unit": "min"}, {**row, "actual": "1 3/4", "require_unit": False},
               {**row, "unit": "h", "answer_type": "auto"}]
    assert grade(["--unit", "h", "--require-unit", "--answer-type", "mixed_number"], records) == [
        "equivalent", "not_equivalent", "equivalent", "unsupported_expression"]
    rewards = make_reward_from_columns()(["105 min", "1 3/4 kg", "1 3/4"], ["1 3/4"] * 3,
        answer_type=["mixed_number"] * 3, unit=["h"] * 3, require_unit=[True] * 3)
    assert rewards == [1.0, 0.0, None]
