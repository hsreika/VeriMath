"""Compare mixed training rollouts with per-question CLI grading."""

import json
import subprocess
import sys

import pytest
from verimath.trl import make_reward, make_reward_from_columns


@pytest.mark.parametrize("workers", [1, 4])
def test_mixed_rubrics_match_cli_in_input_order(workers):
    rows = [
        {"expected": "45", "actual": "3/4 h", "unit": "min", "require_unit": True},
        {"expected": "(1,2)", "actual": "(2,1)", "answer_type": "tuple"},
        {"expected": "45", "actual": "45", "unit": "min", "require_unit": True},
        {"expected": "45", "actual": "45", "unit": "min", "require_unit": False},
        {"expected": "A", "actual": "Final answer: B", "choices": "ABC"},
        {"expected": "0.5", "actual": "0.51", "abs_tol": "0.01"},
        {"expected": "{1,2}", "actual": "{2,1,1}", "answer_type": "set"},
        {"expected": "t<=2", "actual": "t in (-inf,2]", "variable": "t"},
        {"expected": "1", "actual": "1", "extraction": "final_line"},
        {"expected": "1", "actual": "1", "extraction": "strict"},
    ]
    graded = subprocess.run(
        [sys.executable, "-Im", "verimath", "batch", "--completion"],
        input=b"\n".join(json.dumps(r).encode() for r in rows),
        capture_output=True,
        check=True,
    )
    scores = {"equivalent": 1.0, "not_equivalent": 0.0}
    want = [scores.get(json.loads(line)["result"]["status"]) for line in graded.stdout.splitlines()]
    assert want == [1.0, 0.0, None, 1.0, 0.0, 1.0, 1.0, 1.0, None, 1.0]
    keys = set().union(*(r.keys() for r in rows)) - {"expected", "actual"}
    cols = {key: iter([r.get(key) for r in rows]) for key in keys}
    completions = ([{"role": "assistant", "content": r["actual"]}] for r in rows)
    assert (
        make_reward_from_columns(workers=workers)(
            completions, (r["expected"] for r in rows), **cols, trainer_state=object()
        )
        == want
    )
    assert make_reward()(["45"], ["45"], unit=["min"], require_unit=[True]) == [1.0]


def test_diagnostics_and_scores_survive_interleaving_and_chunk_limits():
    seen = []

    def capture(result):
        seen.append((result.side, result.status))
        return -float(len(seen))

    grade = make_reward_from_columns(capture)
    answers = ["1"] * 4095 + ["45", "\ud800", "A/C", "45 kg", " " * (8 * 1024 * 1024 + 1), "A"]
    keys = ["1"] * 4095 + ["45", "A", "A", "45", "45", "A"]
    units = [None] * 4095 + ["min", None, None, "min", "min", None]
    choices = [None] * 4095 + [None, "AB", "AB", None, None, "AB"]
    assert grade(answers, keys, unit=units, require_unit=(bool(u) for u in units), choices=choices) == (
        [1.0] * 4095 + [-1.0, -2.0, -3.0, 0.0, -4.0, 1.0]
    )
    assert seen == [
        ("actual", "inconclusive"),
        ("actual", "parse_failure"),
        ("actual", "unsupported_expression"),
        ("actual", "resource_limit_exceeded"),
    ]


def test_malformed_columns_and_settings_fail_actionably():
    grade = make_reward_from_columns()
    with pytest.raises(ValueError, match="workers"):
        make_reward_from_columns(workers=0)
    assert grade([], [], unit=[]) == []
    assert grade(["1"], ["1"], trainer_state=object()) == [1.0]
    for kwargs in [{"unit": "min"}, {"choices": {}}, {"abs_tol": [0.01]}, {"require_unit": [1]}]:
        with pytest.raises(TypeError):
            grade(["1"], ["1"], **kwargs)
    for kwargs in [{"unit": []}, {"unit": ["min", "min"]}, {"unit": ["min"], "choices": []}]:
        with pytest.raises(ValueError):
            grade(["1"], ["1"], **kwargs)
    with pytest.raises(ValueError, match="row 2"):
        grade(["1", "1"], ["1", "1"], choices=[None, "AB"], unit=[None, "min"])
    with pytest.raises(RuntimeError, match="expected"):
        grade(["1"], ["1 kg"], unit=["min"])
    with pytest.raises(ValueError, match="row 1 exceeds 256"):
        grade(["1"], ["1"], unit=["u" * 257])
    assert grade(["60 s"], ["1"], unit=["min"]) == [1.0]


def test_policy_cache_eviction_keeps_tolerance_and_reference_separate():
    grade = make_reward_from_columns()
    limits = [str(i) for i in range(20)]
    for ordered in (limits, list(reversed(limits))):
        got = grade(["11"] * 20, ["1"] * 20, abs_tol=ordered)
        assert got == [float(int(bound) >= 10) for bound in ordered]


def test_acceptable_keys_in_fixed_and_mixed_rewards():
    keys = [["22", "94"]] * 4
    inputs = ["22 cm²", "0.0094 m²", "95 cm²", "94"]
    wanted = [1.0, 1.0, 0.0, None]
    assert make_reward(unit="cm²", require_unit=True)(inputs, keys) == wanted
    mixed = make_reward_from_columns(workers=2)
    assert mixed(inputs + ["B", "C", ".5"], keys + [("A", "B"), ["A", "B"], "1/2"],
                 unit=["cm²"] * 4 + [None] * 3, require_unit=[True] * 4 + [None] * 3,
                 choices=[None] * 4 + ["ABC", "ABC", None]) == wanted + [1.0, 0.0, 1.0]
    ambiguous = "Final answer: 22\nFinal answer: 94"
    assert make_reward()([ambiguous, "22 or 94", "1"], [keys[0], keys[0], ["x<1", "1"]]) == [None, None, 1.0]
    assert make_reward()(["2"], [["1", "x<1"]]) == [None]


def test_acceptable_keys_preserve_reference_errors_and_score_order():
    seen = []

    def ungraded(result):
        seen.append((result.side, result.status))
        return None

    grade = make_reward_from_columns(ungraded)
    assert grade(["1", "unreadable", "B"], [["1", "x/x"], ["2", "3"], ["A", "B"]],
                 choices=[None, None, "AB"]) == [None, None, 1.0]
    assert seen == [("expected", "unsupported_expression"), ("actual", "unsupported_expression")]
    assert grade(["1"] * 4095 + ["2", "3"], ["1"] * 4095 + [["1", "2"], ("1", "2")]) == [1.0] * 4096 + [0.0]
    with pytest.raises(RuntimeError, match="expected"):
        make_reward()(["1"], [["1", "x/x"]])
    for bad in ([], ["1"] * 65, [1], {"1", "2"}):
        with pytest.raises((TypeError, ValueError), match="row 2"):
            grade(["1", "2"], ["1", bad])


def test_acceptable_keys_snapshot_before_the_next_row():
    shared = ["1", "2"]

    def rows():
        yield shared
        shared[1] = "3"
        yield shared

    class AlwaysEqual(str):
        def __eq__(self, other):
            return True

    reward = make_reward()
    assert reward(["2", "2"], rows()) == [1.0, 0.0]
    assert reward(["2", "2"], [[AlwaysEqual("1"), "2"], ["1", "1"]]) == [1.0, 0.0]
