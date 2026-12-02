"""Exact absolute-error grading uses a rational oracle across every public entry point."""
from fractions import Fraction
import json
import subprocess
import sys

from hypothesis import given, settings, strategies as st
import pytest
from verimath import Verifier, VerificationError, verify
from verimath.trl import make_reward


def test_numeric_policy_and_preparation():
    numeric = Verifier(abs_tol="0.010")
    assert verify("0.6956", "0.70").equivalent is False
    assert numeric.verify("0.6956", "0.70").equivalent is True
    assert numeric.verify("0", "0.0100000000000000000000000000000001").equivalent is False
    assert numeric.verify("10000000000000000001", "10000000000000000000").equivalent is False
    p = numeric.prepare("-1/3")
    same = Verifier(abs_tol=".01")
    assert p.compare(same.prepare("-103/300")).equivalent is True
    assert p.verify("-103/300").equivalent is True
    assert p.verify("-10301/30000").equivalent is False
    for other in (Verifier(), Verifier(abs_tol=".1")):
        assert p.compare(other.prepare("-1/3")).equivalent is None
    assert numeric.verify("sqrt(4)", "2").equivalent is True
    for source in ("x-x", "x=1", "1=1", "sqrt(-1)", "{1}", "[0,1]", "1/0"):
        got = numeric.verify("1", source)
        assert got.equivalent is None and got.side == "actual"
        with pytest.raises(VerificationError) as exc:
            numeric.prepare(source)
        assert exc.value.result.side == "expected"
    assert Verifier(abs_tol="0").verify("1/3", ".3333333333333333").equivalent is False
    assert Verifier(abs_tol="."+ "0"*250+"1").verify("0", "0").equivalent is True
    for choice in ({"choices": "AB"}, {"variable": "t"}, {"answer_type": "tuple"}):
        with pytest.raises(ValueError):
            Verifier(abs_tol="0.1", **choice)
    for bound in ("-1", "", ".", "1.", "0..1", "1/2", "1e-6", "NaN", "9"*257, "٠"):
        with pytest.raises(ValueError):
            Verifier(abs_tol=bound)
    with pytest.raises(TypeError):
        Verifier(abs_tol=0.01)
    with pytest.raises(ValueError, match="bit limit"):
        Verifier(bits=3, abs_tol="0.01")


@settings(max_examples=128, deadline=None)
@given(st.integers(-10**18, 10**18), st.integers(1, 10**9),
       st.integers(0, 10**6), st.integers(0, 12))
def test_inclusive_boundaries_against_fractions(numerator, denominator, coefficient, places):
    ref = Fraction(numerator, denominator)
    epsilon = Fraction(coefficient, 10**places)
    delta = Fraction(1, 10**(places+8))
    bound = f"{coefficient // 10**places}.{coefficient % 10**places:0{places}d}" if places else str(coefficient)
    values = [ref, ref+epsilon, ref-epsilon, ref+epsilon+delta, ref-epsilon-delta]
    grader = Verifier(abs_tol=bound)
    observed = grader.verify_batch([(str(ref), str(v)) for v in values])
    assert [r.equivalent for r in observed] == [abs(ref-v) <= epsilon for v in values]


def test_jsonl_overrides_and_learner_text():
    cli = [sys.executable, "-Im", "verimath"]
    rows = [
        dict(expected="0", actual=".01"),
        dict(expected="0", actual=".01", answer_type="auto"),
        dict(expected="0", actual=".02", abs_tol=".02"),
        dict(expected="B", actual="(B)", choices="AB"),
        dict(expected="0", actual="0", abs_tol=".01", choices="AB"),
        dict(expected="0", actual="0", abs_tol=0.01),
    ]
    raw = b"\n".join(json.dumps(r).encode() for r in rows)
    child = subprocess.run([*cli, "batch", "--abs-tol", ".01"], input=raw, capture_output=True)
    assert child.returncode == 2
    out = [json.loads(line) for line in child.stdout.splitlines()]
    assert [r["result"]["status"] for r in out[:4]] == ["equivalent","not_equivalent","equivalent","equivalent"]
    assert [r["error"]["code"] for r in out[4:]] == ["invalid_record"]*2
    single = subprocess.run([*cli, "explain", "--abs-tol", ".01", "0.6956", "0.70"], capture_output=True)
    assert single.returncode == 0 and b"within absolute tolerance" in single.stdout
    rank = make_reward(abs_tol="0.01", extraction="final_line")
    assert rank(["Final answer: 0.70", "Final answer: .71", "Final answer: x"], ["0.6956"]*3) == [1., 0., None]
