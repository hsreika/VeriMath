import json
from pathlib import Path

import pytest

from examples.trl_numeric_choices import make_numeric_choice_reward
from verimath import VerificationError


def test_letter_value_agreement_and_end_of_generation():
    grade = make_numeric_choice_reward(2)
    options = ["1/4", "2/4", "3/4", "1"]
    replies = ["Answer: B. 0.50", "B. 0.51", "A. 2/4", "D. 4/4.", "B", "B. 1/2",
               "B. 1/2\nD. 1", "B. 1/0", "E. 1/2", [{"role": "assistant", "content": "The correct answer is B."}]]
    ids = [[42, 2] for _ in replies]
    ids[5] = [42]
    assert grade(replies, ids, ["B"] * len(replies), [options] * len(replies)) == [
        1, None, None, 0, 1, None, None, None, None, 1
    ]


def test_each_row_uses_its_own_options_and_key():
    grade = make_numeric_choice_reward(2)
    options = [["1", "2", "3", "4"], ["2", "1", "3", "4"], ["1", "2", "3", "4"]]
    assert grade(["A. 1"] * 3, [[2]] * 3, ["A", "A", "B"], options) == [1, None, 0]
    with pytest.raises(ValueError):
        grade(["A"], [], ["A"], options[:1])
    with pytest.raises(ValueError):
        grade(["A"], [[2]], ["AB"], options[:1])
    # A bad teacher key must surface even when a model reply is truncated.
    with pytest.raises(VerificationError):
        grade(["A"], [[5]], ["A"], [["1", "2", "3", "1/0"]])
    assert grade(["A"], [[2]], ["A"], options[:1]) == [1]


def test_exact_value_policy_with_multiple_labels_for_the_same_number():
    values = ["2/5", "2/7", "10/35", "99/250", "100/249"]
    replies = ["B", "B. 10/35", "C", "D", "D. 2/7", "F", "B"]
    ids = [[2]] * 6 + [[42]]
    args = replies, ids, ["C"] * len(replies), [values] * len(replies)
    assert make_numeric_choice_reward(2, choices="ABCDE")(*args) == [0, 0, 1, 0, None, None, None]
    by_value = make_numeric_choice_reward(2, choices="ABCDE", score_by="value")
    assert by_value(*args) == [1, 1, 1, 0, None, None, None]
    # An invalid option is a dataset error even when the reply is truncated.
    with pytest.raises(VerificationError):
        by_value(["B"], [[]], ["B"], [values[:4] + ["1/0"]])
    # Labels map to caller-supplied order, including nonconsecutive labels.
    reordered = make_numeric_choice_reward(2, choices="ZBA", score_by="value")
    assert reordered(["B", "A", "Z. 1/2"], [[2]] * 3, ["Z"] * 3,
                     [["0.50", "1/2", "0.51"]] * 3) == [1, 0, 1]
    with pytest.raises(ValueError, match="score_by"):
        make_numeric_choice_reward(2, score_by="approximate")


@pytest.mark.parametrize(("filename", "expected_decided", "expected_value_replies"), [
    ("trl-generated-results.json", 30, 28),
    ("trl-device-results.json", 54, 46),
])
def test_replay_generated_replies_and_change_the_option_table(filename, expected_decided, expected_value_replies):
    archive = Path(__file__).resolve().parents[1] / "benchmarks" / filename
    report = json.loads(archive.read_bytes())
    grade = make_numeric_choice_reward(2)  # EOS in the pinned SmolLM2 snapshot.
    decided = value_replies = 0
    for run in report["runs"]:
        for sample in run["samples"]:
            _, options, key = report["questions"][sample["question"]]
            reply, ids = sample["reply"], sample["ids"]
            # Enumerate observed single-line spellings from the question's option
            # table, independently of the callback's parser and reward receipt.
            spellings = {}
            for letter, value in zip("ABCD", options, strict=True):
                for bare in (letter, f"{letter}.", f"The correct answer is {letter}.", f"The answer is {letter}."):
                    spellings[bare] = (letter, False)
                for numbered in (f"{letter}. {value}", f"{letter}. {value}.", f"Answer: {letter}. {value}",
                                 f"The correct answer is {letter}. {value}"):
                    spellings[numbered] = (letter, True)
            letter, has_value = spellings.get(reply.strip(), (None, False))
            expected = None if ids[-1] != 2 or letter is None else float(letter == key)
            assert grade([reply], [ids], [key], [options]) == [expected] == [sample["score"]]
            if expected is not None:
                decided += 1
                assert grade([reply], [ids[:-1]], [key], [options]) == [None]
                if has_value:
                    value_replies += 1
                    rotated = options[1:] + options[:1]
                    assert grade([reply], [ids], [key], [rotated]) == [None]
    assert (decided, value_replies) == (expected_decided, expected_value_replies)
