"""Exercise the installed reward callback with rollout-sized inputs."""
import pytest
from verimath.trl import make_reward


@pytest.mark.parametrize("prefix", ["Reason. " * 4096, "数学" * 8192])
def test_long_rollout_preserves_every_score(prefix):
    suffixes = [r"\boxed{1}", r"\boxed{2}", r"\boxed{x/x}"]
    actual = (prefix + " Final: " + suffix for _ in range(90) for suffix in suffixes)
    assert make_reward()(actual, ["1"] * 270) == [1., 0., None] * 90


def test_row_diagnostics_preserve_neighbors_across_batches():
    diagnostics = []

    def record(result):
        diagnostics.append((result.status, result.side))
        return -1.

    # Exercise the exact count boundary, a single row above the batch byte cap,
    # and a surrogate handled by the verifier's structured Unicode diagnostic.
    answers = ["1"] * 4096 + ["x" * (8 * 1024 * 1024 + 1), "\ud800", "2"]
    assert make_reward(record)(answers, ["1"] * len(answers)) == [1.] * 4096 + [-1., -1., 0.]
    assert diagnostics == [("resource_limit_exceeded", "actual"), ("parse_failure", "actual")]


def test_invalid_message_and_reference_are_actionable():
    reward = make_reward()
    with pytest.raises(ValueError, match="assistant"):
        reward([[{"role": "user", "content": "1"}]], ["1"])
    with pytest.raises(TypeError, match="text"):
        reward([[{"role": "assistant", "content": None}]], ["1"])
    with pytest.raises(TypeError, match="ground_truth"):
        reward(["1"], [None])


def test_multivariate_rewards():
    from verimath.trl import make_reward_from_columns

    keys = ["x+y"] * 3
    answers = ["y+x", "x-y", "(x^2+x*y)/x"]
    assert make_reward(variables="x,y")(answers, keys) == [1., 0., None]
    assert make_reward_from_columns()(answers, keys, variables=["y,x"]*3) == [1., 0., None]


def test_problem_variable_is_shared_across_rollouts():
    grade = make_reward(variable="a")
    assert grade(["[3,inf)", "a in (3,inf)", "x>=3", r"a \boxed{3}"],
                 ["a>=3"] * 3 + ["3"]) == [1., 0., None, None]
