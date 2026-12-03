import pytest

from verimath import compat


def test_raw_math_verify_migration_and_no_string_equality_fallback():
    assert compat.verify(r"\boxed{1/2}", r"Working. \boxed{0.5}") is True
    assert compat.verify("x < 2", "x <= 2") is False
    for gold, target in [("unsupported", "unsupported"), ("1", "x/x"), ("2", "Final answer: 2\nFinal answer: 3")]:
        result = compat.compare(gold, target)
        assert result.equivalent is None
        with pytest.raises(compat.UndecidedError) as raised:
            compat.verify(gold, target)
        assert (raised.value.result.status, raised.value.result.side) == (result.status, result.side)
    with pytest.raises(TypeError, match="original"):
        compat.verify(["1"], ["1"])
    with pytest.raises(TypeError):
        compat.verify("1", "1", numeric_precision=7)


def test_openr1_trl_callback_with_solution_column():
    messages = [[{"role": "assistant", "content": text}] for text in ("Final answer: 2", "1", "x/x", "1")]
    assert compat.accuracy_reward(messages, ["2", "2", "1", "?"], prompts=["p"] * 4) == [1., 0., None, None]
    with pytest.raises(ValueError):
        compat.accuracy_reward(messages, ["2"])
    with pytest.raises(compat.UndecidedError) as error:
        compat.accuracy_reward(["a" * 65537], ["1"])
    assert error.value.result.status == "resource_limit_exceeded"


def test_verl_scalar_callback_and_optional_upstream_control():
    from examples.verl_reward import compute_score
    for actual in ("2", "3", "x/x"):
        v = compat.compare("2", actual)
        score = compute_score("math", actual, "2", ungraded_score=0.0)
        assert score["verimath_status"] == v.status
        assert score["verimath_decided"] is (v.equivalent is not None)
    upstream = pytest.importorskip("math_verify")
    for text, expected in [(r"\boxed{1/2}", True), (r"\boxed{2}", False)]:
        a, b = [upstream.parse(t, parsing_timeout=None) for t in (r"\boxed{0.5}", text)]
        assert upstream.verify(a, b, timeout_seconds=None) is compat.verify(r"\boxed{0.5}", text) is expected
