import operator
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction

import pytest
import sympy as sp
from hypothesis import given, settings, strategies as st
from verimath import Verifier, VerificationError, verify
from verimath.trl import make_reward

ints = st.integers(-20, 20)
positive = st.integers(1, 20)
settings.register_profile("local_exact", max_examples=120, deadline=None, derandomize=True)
settings.load_profile("local_exact")


@given(ints, positive, ints, positive, st.sampled_from(["+", "-", "*"]))
def test_fraction_reference(a, b, c, d, op):
    exact = {"+": operator.add, "-": operator.sub, "*": operator.mul}[op](Fraction(a, b), Fraction(c, d))
    candidate = f"({a}/{b}){op}({c}/{d})"
    assert verify(str(exact), candidate).equivalent is True
    assert verify(str(exact + Fraction(1, 1000)), candidate).equivalent is False


@given(ints, ints, st.integers(0, 5))
def test_polynomial_expansion_and_near_miss(a, b, n):
    x = sp.Symbol("x", real=True)
    expanded = str(sp.expand((a*x+b)**n)).replace("**", "^")
    source = f"({a}*x+{b})^{n}"
    assert verify(source, expanded).equivalent is True
    assert verify(source, f"({expanded})+x").equivalent is False


@given(ints, ints, positive, st.booleans())
def test_affine_set_oracle(a, b, scale, closed):
    x = sp.Symbol("x", real=True)
    lo, hi = sorted((a, b))
    ref = f"{lo}<x<{hi}"
    actual = f"{scale*hi}{'>=' if closed else '>'}{scale}*x>{scale*lo}"
    oracle = sp.Interval.open(lo, hi) == sp.Interval(lo, hi, left_open=True, right_open=not closed)
    assert verify(ref, actual).equivalent == oracle


@given(st.text(max_size=100))
def test_arbitrary_text_is_total_and_repeatable(text):
    # Python's UTF-8 interface accepts Unicode scalar values.
    p = Verifier(timeout_ms=5000).prepare("1")
    assert p.verify(text).status == p.verify(text).status


def test_bindings_lifecycle_and_accounting():
    v = Verifier(cache_size=1)
    p = v.prepare(r"\frac{1}{2}")
    assert p.verify(".5").equivalent
    assert v.prepare("x").verify("x").equivalent
    with ThreadPoolExecutor(max_workers=8) as pool:
        assert all(pool.map(lambda _: p.verify("1/2").equivalent, range(100)))
    with pytest.raises(VerificationError) as exc:
        v.prepare("1/0")
    assert exc.value.result.status == "inconclusive"
    with pytest.raises(VerificationError) as exc:
        v.verify_batch([("1", "1")] * 4097)
    assert exc.value.result.side == "batch"
    with pytest.raises(ValueError):
        Verifier(depth=33)
    with pytest.raises(TypeError):
        bool(v.verify("1", "1/0"))
    assert Verifier(timeout_ms=0).verify("1", "1").equivalent is None
    assert v.verify_batch([]) == []


def test_trl_reward_contract():
    reward = make_reward()
    assert reward([r"Final: $2 \times \boxed{3}$.", r"Final: $\boxed{6}$."], ["3", "6"]) == [None, 1.]
    assert reward([r"Thus $\boxed{|x|<1}$.", "|x|<=1"], ["-1<x<1"]*2) == [1., 0.]
    responses = ["Here is my result. " + r"\boxed{.5}", [{"role": "assistant", "content": "2"}], "1/0"]
    assert reward(completions=responses, ground_truth=["1/2","1","1"], prompts=[]) == [1., 0., None]
    assert make_reward(lambda r: -0.25)(["1/0"], ["1"]) == [-0.25]
    with pytest.raises(ValueError):
        reward(["1"], [])
    with pytest.raises(RuntimeError, match="expected"):
        reward(["1"], ["1/0"])


def test_python_text_boundary_and_prepared_comparison():
    v = Verifier()
    rows = v.verify_batch([("1", "\ud800"), ("1", "1"), ("\ud800", "1")])
    assert [(r.status, r.side) for r in rows] == [
        ("parse_failure", "actual"), ("equivalent", None), ("parse_failure", "expected")]
    a, b = v.prepare("1<x<3"), v.prepare("3>x>1")
    assert a.compare(b).equivalent is True
    assert a.compare(v.prepare("x")).status == "inconclusive"
    assert v.prepare("|x|=x").compare(v.prepare("x>=0")).equivalent
    results = Verifier(bits=5).verify_batch([("1=1", "|16*x| < 16*x+1"), ("1=1","|x|>=0")])
    assert [(r.status, r.side) for r in results] == [("resource_limit_exceeded", "actual"), ("equivalent", None)]
    with pytest.raises(VerificationError) as exc:
        v.verify_batch([("1", " " * 4096)] * 2048)
    assert exc.value.result.side == "batch"


def test_bad_reference_precedes_candidate_conversion_failure():
    v = Verifier(input_bytes=12)
    for actual in ("1" * 13, "\ud800"):
        result = v.verify("sqrt(2)", actual)
        (batch_result,) = v.verify_batch([("sqrt(2)", actual)])
        for verdict in (result, batch_result):
            assert (verdict.status, verdict.side) == ("unsupported_expression", "expected")
    for expected, side in (("é" * 8, "expected"), ("1", "actual")):
        result = v.verify(expected, "1" * 13)
        assert (result.status, result.side) == ("resource_limit_exceeded", side)
