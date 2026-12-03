"""A TRL reward for labelled numeric options and a model with one EOS token."""

from functools import lru_cache
import re

from verimath import Verifier
from verimath.trl import default_ungraded


NUMBER = r"[+-]?[0-9]+(?:/[0-9]+|\.[0-9]+)?"
SUBMISSION = re.compile(
    rf"(?:(?i:(?:final answer|answer):|the (?:correct )?answer is)[ \t]*)?"
    rf"([A-Z])(?:\.[ \t]+({NUMBER}))?\.?", re.ASCII
)


def make_numeric_choice_reward(eos_token_id: int, *, choices="ABCD", score_by="label"):
    """Use ground_truth='B' and option_values=['1/4', '2/4', '3/4', '4/4'].

    Supply the original generated completion_ids from TRL. A token-limited
    response, a conflict, or a reply outside the single-line format abstains.
    Replies are limited to 256 characters and option keys to 64. Invalid dataset
    keys and operational failures raise. Options follow the order in choices.
    Use score_by="value" to accept every label with the same exact numeric
    value as the keyed option. The default requires the keyed label.
    """
    numbers = Verifier()
    if not isinstance(choices, str):
        raise TypeError("choices must be a string of option labels")
    labels = Verifier(choices=choices, extraction="strict")
    if score_by not in ("label", "value"):
        raise ValueError("score_by must be 'label' or 'value'")

    @lru_cache(maxsize=32)
    def prepare_options(values):
        if not all(re.fullmatch(NUMBER, value) for value in values):
            raise ValueError("each option must be an integer, decimal or fraction")
        return tuple(numbers.prepare(value) for value in values)

    def reward(completions, completion_ids, ground_truth, option_values, **kwargs):
        scores = []
        for reply, ids, key, values in zip(completions, completion_ids, ground_truth, option_values, strict=True):
            if not isinstance(key, str) or len(key) != 1 or key not in choices:
                raise ValueError(f"ground_truth must be one of {choices}")
            if not isinstance(values, (list, tuple)) or len(values) != len(choices):
                raise ValueError(f"option_values must contain one number for each label in {choices}")
            if any(not isinstance(value, str) or len(value) > 64 for value in values):
                raise ValueError("each option must be a number of at most 64 characters")
            options = prepare_options(tuple(values))
            if not isinstance(reply, str):
                if not reply or reply[-1].get("role") != "assistant":
                    raise ValueError("expected a final assistant reply")
                reply = reply[-1]["content"]
            if not isinstance(reply, str):
                raise TypeError("expected text in the assistant reply")
            finished = len(ids) > 0 and ids[-1] == eos_token_id
            match = SUBMISSION.fullmatch(reply.strip()) if finished and len(reply) <= 256 else None
            if not match or match[1] not in choices:
                scores.append(None)
                continue
            letter, value = match.groups()
            selected = choices.index(letter)
            if value is not None:
                result = options[selected].verify(value)
                if result.equivalent is not True:
                    scores.append(default_ungraded(result) if result.equivalent is None else None)
                    continue
            if score_by == "value":
                result = options[choices.index(key)].compare(options[selected])
            else:
                result = labels.verify(key, letter)
            scores.append(default_ungraded(result) if result.equivalent is None else float(result.equivalent))
        return scores

    return reward
