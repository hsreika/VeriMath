import pytest

from verimath import PreparedAnswers, VerificationError, Verifier
from verimath._references import grade_references
from verimath.trl import make_reward_from_columns


@pytest.mark.parametrize("config,keys,actual,index,status", [
    ({}, ["1", "2"], "3", 1, "not_equivalent"),
    ({}, ["0", "x<1", "x>3"], "1", 2, "inconclusive"),
    ({}, ["x<1", "2", "1"], "1", 3, "equivalent"),
    ({"extraction": "completion"}, ["0", "3"], "推理\n" + r"\boxed{3+}", 1, "parse_failure"),
    ({"extraction": "final_line"}, ["0", "3"], "計算\nFinal answer: 3", 2, "equivalent"),
    ({"extraction": "gsm8k"}, ["work\n#### -1", "#### 3"], "work\nA: 3", 2, "equivalent"),
    ({"unit": "cm²", "require_unit": True}, ["22", "94"], "94", 1, "inconclusive"),
    ({"unit": "cm²"}, ["22", "94"], "1 s", 1, "not_equivalent"),
    ({}, ["1", "2"], "\ud800", 1, "parse_failure"),
    ({"input_bytes": 4}, ["1", "2"], "数学", 1, "resource_limit_exceeded"),
    ({"abs_tol": ".01", "work": 19}, ["2", "3", "sqrt(2)"], "sqrt(2)", 3, "equivalent"),
    ({"abs_tol": ".01", "work": 16}, ["2", "sqrt(2)"], "sqrt(2)", 1, "resource_limit_exceeded"),
    ({}, ["3", "x/x"], "3", 2, "unsupported_expression"),
    ({}, ["3", "x/x"], "\ud800", 2, "unsupported_expression"),
])
def test_shared_candidate_preserves_the_selected_comparison(config, keys, actual, index, status):
    verifier = Verifier(**config)
    selected, result = grade_references(verifier, iter(keys), actual)
    assert (selected, result.status) == (index, status)
    single = verifier.verify(keys[index - 1], actual)
    for field in ("status", "equivalent", "message", "side", "offset", "witness"):
        assert getattr(result, field) == getattr(single, field)
    if single.side == "expected":
        with pytest.raises(VerificationError) as raised:
            verifier.prepare_any(keys)
        assert raised.value.reference_index == index
        public = raised.value.result
    else:
        selected, public = verifier.prepare_any(keys).verify(actual)
        assert selected == index
    for field in ("status", "equivalent", "message", "side", "offset", "witness"):
        assert getattr(public, field) == getattr(single, field)


def test_prepared_list_owns_its_snapshot_and_respects_its_rubric():
    keys = ["22", "94", "94"]
    accepted = Verifier(unit="cm²", require_unit=True).prepare_any(keys)
    assert isinstance(accepted, PreparedAnswers)
    keys.clear()
    index, result = accepted.verify("0.0094 m²")
    assert (index, result.equivalent) == (2, True)
    assert accepted.verify("94")[1].equivalent is None
    assert accepted.verify("95 cm²")[1].equivalent is False


def test_preparation_validates_size_types_and_keys_in_order():
    v = Verifier()
    assert v.prepare_any(tuple(map(str, range(64)))).verify("63")[0] == 64
    for invalid in ([], ["1"] * 65):
        with pytest.raises(ValueError, match="1 to 64"):
            v.prepare_any(invalid)
    with pytest.raises(TypeError, match="list or tuple"):
        v.prepare_any("12")
    with pytest.raises(TypeError, match="reference 2 must be text"):
        v.prepare_any(["1", 2])
    with pytest.raises(VerificationError, match="reference 2") as failed:
        v.prepare_any(["1", "\ud800", 2])
    assert (failed.value.reference_index, failed.value.result.side) == (2, "expected")
    with pytest.raises(VerificationError) as single:
        v.prepare("x/x")
    assert single.value.reference_index is None


def test_training_reuses_only_identical_keys_with_the_same_rubric():
    class EqualText(str):
        def __eq__(self, other):
            return True

    reward = make_reward_from_columns(lambda r: -1. if r.side == "expected" else None)
    keys = [["1", "2"], ["1", EqualText("3")], ["1", "x/x"], ["1", "2"], "1", ["1", "2"]]
    # The same literal answer means different quantities across the two rubrics.
    assert reward(["2 cm", "2 cm", "1 cm", ".02 m", "1", "2 cm"], keys,
                  unit=["cm", "cm", "cm", "m", None, "cm"]) == [1., 0., -1., 0., 1., 1.]
