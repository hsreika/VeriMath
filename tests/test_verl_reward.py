"""Exercise the veRL callback contract without installing a training stack."""
import pytest

from examples.verl_reward import compute_score, compute_score_from_rubric


def test_multivariate_rubric():
    from examples.verl_reward import compute_score_from_rubric

    key = {"expected": "(x+y)^2", "variables": "x,y"}
    assert compute_score_from_rubric("math", "x^2+y^2+2x y", key)["score"] == 1.
    assert compute_score_from_rubric("math", "x^2+y^2", key)["score"] == 0.


def test_decisions_and_explicit_numeric_fallback():
    def score(answer, **settings):
        return compute_score("math", answer, "B", choices="ABCD", **settings)

    assert score("(B)") == {"score": 1.0, "verimath_status": "equivalent", "verimath_decided": True}
    assert score("A") == {"score": 0.0, "verimath_status": "not_equivalent", "verimath_decided": True}
    with pytest.raises(ValueError, match="ungraded submission"):
        score("A or B")
    assert score("A or B", ungraded_score=0.25) == {
        "score": 0.25, "verimath_status": "unsupported_expression", "verimath_decided": False}


@pytest.mark.parametrize("fallback", [True, "0", -1, 2, float("nan"), float("inf")])
def test_invalid_fallback_fails_even_on_a_decided_row(fallback):
    with pytest.raises(ValueError, match="ungraded_score"):
        compute_score("math", "1", "1", ungraded_score=fallback)


def test_run_settings_control_the_rubric():
    assert compute_score("math", "t+1", "1+t", variable="t")["score"] == 1
    assert compute_score("math", "(2,1)", "(1,2)", answer_type="tuple")["score"] == 0
    with pytest.raises(ValueError, match="ungraded submission"):
        compute_score("math", "x/x", "1", extra_info={"ungraded_score": 1})


def test_invalid_reference_and_work_limit_propagate_under_numeric_policy():
    for expected, actual, side in [("1/0", "1", "expected"), ("1", "2^1000000", "actual")]:
        with pytest.raises(RuntimeError, match=side):
            compute_score("math", actual, expected, ungraded_score=0)


def test_row_rubrics_keep_the_scoring_policy_with_the_answer_key():
    def score(actual, **key):
        return compute_score_from_rubric("math", actual, key,
                                         extra_info={"abs_tol": "100", "ungraded_score": 1})

    assert score("3/4 h", expected="45", unit="min", require_unit=True, choices=None)["score"] == 1
    assert score("3.01", expected="3", abs_tol="0.01")["score"] == 1
    assert score("3.01", expected="3", abs_tol=None)["score"] == 0
    assert score("work\n#### 2", expected="2", extraction="gsm8k")["score"] == 1
    with pytest.raises(ValueError, match="ungraded submission"):
        score("A or B", expected="B", choices="ABC")
    with pytest.raises(RuntimeError, match="expected"):
        compute_score_from_rubric("math", "1", {"expected": "1/0"}, ungraded_score=1)


@pytest.mark.parametrize("key, message", [
    ("1", "expected answer string"), ({"expected": 1}, "expected answer string"),
    ({"expected": "1", "ungraded_score": None}, "unknown ground_truth field"),
    ({"expected": "45", "require_unit": 1}, "boolean"),
    ({"expected": "1", "unit": ["min"]}, "string"),
    ({"expected": "1", "abs_tol": "0" * 257}, "256"),
])
def test_invalid_row_rubrics_propagate_under_numeric_policy(key, message):
    with pytest.raises(ValueError, match=message):
        compute_score_from_rubric("math", "1", key, ungraded_score=0)


def test_accepted_answers_keep_the_selected_key_and_fallback_policy():
    def grade(keys, actual, **options):
        return compute_score_from_rubric("math", actual, {"expected": keys, **options},
                                         ungraded_score=0.25, include_reference_index=True)

    assert grade(["22", "94"], ".0094 m²", unit="cm²") == {
        "score": 1., "verimath_reference_index": 2, "verimath_status": "equivalent", "verimath_decided": True}
    assert grade("22", "23")["verimath_reference_index"] == 1
    undecided = grade(["0", "x<1"], "1")
    assert undecided["score"] == 0.25 and undecided["verimath_reference_index"] == 2
    with pytest.raises(RuntimeError, match="reference 2 .*expected"):
        grade(["1", "x/x"], "1")
    with pytest.raises(RuntimeError, match="actual"):
        grade(["1", "2"], "2^1000000")
    for keys in ([], ["0"] * 65):
        with pytest.raises(ValueError, match="1 to 64"):
            grade(keys, "0")
    with pytest.raises(TypeError, match="reference 2"):
        grade(["1", 2], "1")
    with pytest.raises(ValueError, match="include_reference_index"):
        compute_score("math", "1", "1", include_reference_index="yes")
