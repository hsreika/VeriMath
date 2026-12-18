"""Compare ordered ratio grading with independent cross products of rational entries."""
from fractions import Fraction
import json
import subprocess
import sys

from hypothesis import given, settings, strategies as st
from verimath import Verifier, verify
from verimath.trl import make_reward


def test_ordered_ratio_and_quotient_forms():
    v = Verifier(answer_type="ratio")
    key = v.prepare("0:4:6")
    assert key.compare(v.prepare(r"0 \colon 2 ∶ 3")).equivalent is True
    assert key.verify("0:6:4").equivalent is False
    assert key.verify("2:3").equivalent is False
    assert v.verify("1:0", "17:0").equivalent is True
    assert v.verify("0", "0:5").equivalent is True
    assert v.verify("0", "5:0").equivalent is False
    assert v.verify(r"\frac{3}{5}", "(.2+.1):.5").equivalent is True
    assert key.compare(Verifier(answer_type="tuple").prepare("(0,4,6)")).equivalent is None
    assert verify("2:3", "4:6").equivalent is None
    assert Verifier(unit="ratio").verify("2:3", "4:6").equivalent is None


def test_automatic_completion_can_confirm_literal_ratio_parts_only():
    v = Verifier(completion=True)
    key = v.prepare("2:3")
    line = r"Thus, the ratio \(AB:BC\) is \(\boxed{2 : 3}\)."
    assert key.verify(line).equivalent is True
    assert v.verify("2:3:5", r"The ratio of the lengths is \boxed{2:3:5}.").equivalent is True
    assert key.compare(v.prepare("2:3")).equivalent is None
    for parts in ["4:6", "3:2", "2:3:4", "2:03", "2:0", "2/3", "2:3 or 4:5"]:
        assert key.verify(line.replace("2 : 3", parts)).equivalent is None
    for lead in ["The train arrives at", "The score is", "If true, the ratio is",
                 "The ratio of the examples is", "The ratio is not", "Final answer:"]:
        assert key.verify(lead + r" \(\boxed{2:3}\).").equivalent is None
    for prior in ["3:4.", "The ratio is 3:4.", "Do not submit this.", "Part I.", "For example:"]:
        assert key.verify(prior + "\n" + line).equivalent is None
    assert key.verify("2:3").equivalent is None
    assert Verifier(completion=True, tokens=2).verify("2:3", line).status == "resource_limit_exceeded"
    assert Verifier(completion=True, bits=3).verify("2:8", line).status == "resource_limit_exceeded"


def test_invalid_ratio_diagnostics_and_limits():
    v = Verifier(answer_type="ratio", extraction="final_line")
    for text in ("", "1:", ":1", "2::3", "x-x:2", "1:2=2:4", "1:1/0", "sqrt(2):1", "1:2 or 2:1"):
        assert v.verify("1:2", "Final answer: " + text).equivalent is None, text
    zero = v.verify("0:0:0", "Final answer: 0")
    assert (zero.status, zero.side, zero.offset) == ("inconclusive", "expected", 0)
    bad = v.verify("0:1", "数学\nFinal answer: 0∶-1")
    assert (bad.status, bad.side, bad.offset) == (
        "unsupported_expression", "actual", len("数学\nFinal answer: 0∶".encode()))
    assert v.verify("1:2", "Final answer: " + ":".join(["1"] * 65)).status == "resource_limit_exceeded"
    for limits, key in [({"bits": 4}, "1/13:13"), ({"work": 2}, "2:3"), ({"tokens": 2}, "2:3")]:
        assert Verifier(answer_type="ratio", **limits).verify(key, key).status == "resource_limit_exceeded"


@settings(max_examples=125, deadline=None)
@given(st.lists(st.fractions(min_value=0, max_value=15, max_denominator=12), min_size=2,
                max_size=8).filter(any), st.integers(1, 20))
def test_ratios_match_pairwise_cross_products(parts, scale):
    v = Verifier(answer_type="ratio")
    def write(values):
        return ":".join(map(str, values))
    scaled = [x * scale for x in parts]
    changed = [scaled[0] + Fraction(1, 3), *scaled[1:]]
    cases = [scaled, changed, list(reversed(parts)), [*parts, Fraction(1)]]
    def equivalent(other):
        return len(parts) == len(other) and all(a * d == b * c
            for a, b in zip(parts, other) for c, d in zip(parts, other))
    assert [v.verify(write(parts), write(case)).equivalent for case in cases] == [
        equivalent(case) for case in cases]


def test_ratio_batch_and_reward():
    rows = [dict(expected="1:3:5:7:9", actual=r"Final answer: \boxed{2:6:10:14:18}"),
            dict(expected="2:3", actual="Final answer: 3/2"),
            dict(expected="0:1", actual="Final answer: 0:0")]
    assert make_reward(answer_type="ratio")([r["actual"] for r in rows],
        [r["expected"] for r in rows]) == [1.0, 0.0, None]
    run = subprocess.run([sys.executable, "-m", "verimath", "batch", "--completion"],
                         input="\n".join(json.dumps({**r, "answer_type": "ratio"}) for r in rows),
                         text=True, capture_output=True)
    assert [json.loads(line)["result"]["status"] for line in run.stdout.splitlines()] == [
        "equivalent", "not_equivalent", "inconclusive"]
