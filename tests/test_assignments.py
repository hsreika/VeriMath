import itertools
from fractions import Fraction

import pytest
from hypothesis import given, settings, strategies as st
from verimath import Verifier
from verimath.trl import make_reward, make_reward_from_columns


@settings(max_examples=20, derandomize=True, deadline=None)
@given(st.tuples(*(st.fractions(min_value=-5, max_value=5, max_denominator=12) for _ in range(3))))
def test_permutations_and_perturbed_values(values):
    fields = ("width", "y_1", "θ")
    key = ",".join(f"{f}={n}" for f, n in zip(fields, values))
    ref = Verifier(assignments="θ,width,y_1").prepare(key)
    for order in itertools.permutations(range(3)):
        for delta in (0, Fraction(1, 101)):
            text = ";".join(f"{fields[i]}={values[i] + (delta if i == 1 else 0)}" for i in order)
            assert ref.verify(text).equivalent is (delta == 0)


def test_schema_identity_and_invalid_references():
    a = Verifier(assignments="width,height")
    b = Verifier(assignments=" height, width ")
    ref = a.prepare("height=1,width=2")
    assert ref.compare(b.prepare("width=2,height=1")).equivalent is True
    for other in (Verifier(assignments="x,y").prepare("x=1,y=2"),
                  Verifier(answer_type="tuple").prepare("(1,2)")):
        assert ref.compare(other).equivalent is None
    for key in ("width=2", "width=2,width=2", "=1,width=2", "width=2,height=0/0"):
        result = a.verify(key, key)
        assert result.side == "expected" and result.equivalent is None
    for invalid in ("", "a,", "a,a", "x, pi", "π", "3a", "a, x y", "x"*33,
                    ",".join("v"+str(i) for i in range(17))):
        with pytest.raises(ValueError):
            Verifier(assignments=invalid)
    for options in (dict(choices="AB"), dict(variable="x"), dict(unit="cm"), dict(answer_type="tuple")):
        with pytest.raises(ValueError):
            Verifier(assignments="p,q", **options)


def test_budget_offsets_and_recovery():
    v = Verifier(assignments="α,b", completion=True, tokens=8)
    key = "α=1,b=2"
    text = "解答\n" + r"\boxed{α=1,b=1+1}"
    result = v.verify(key, text)
    assert (result.status, result.side, result.offset) == (
        "resource_limit_exceeded", "actual", text.encode().rindex(b"1"))
    assert v.verify(key, r"\boxed{b=2,\alpha=1}").equivalent is True
    result = v.verify(key, "α=1,β=2")
    assert (result.equivalent, result.offset) == (None, len("α=1,".encode()))
    for text in ("α=1,b=2,", "α=1,b=2=2", "α=1,b=2; b=3", "α=1 and b=2"):
        assert v.verify(key, text).equivalent is None


def test_reward_callbacks_keep_missing_fields_ungraded():
    texts = ["b=2,a=1", "a=2,b=1", "a=1"]
    keys = ["a=1,b=2"] * 3
    assert make_reward(assignments="a,b")(completions=texts, ground_truth=keys) == [1.0, 0.0, None]
    assert make_reward_from_columns()(completions=texts, ground_truth=keys, assignments=["a,b"]*3) == [1.0, 0.0, None]
