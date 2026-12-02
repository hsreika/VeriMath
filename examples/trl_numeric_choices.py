"""A TRL reward for four labelled numeric options and a model with one EOS token."""

from functools import lru_cache
import re

from verimath import Verifier
from verimath.trl import default_ungraded


LABELS = "ABCD"
NUMBER = r"[+-]?[0-9]+(?:/[0-9]+|\.[0-9]+)?"
SUBMISSION = re.compile(
    rf"(?:(?i:(?:final answer|answer):|the (?:correct )?answer is)[ \t]*)?"
    rf"([A-D])(?:\.[ \t]+({NUMBER}))?\.?", re.ASCII
)


def make_numeric_choice_reward(eos_token_id: int):
    """Use ground_truth='B' and option_values=['1/4', '2/4', '3/4', '4/4'].

    Supply the original generated completion_ids from TRL. A token-limited
    response, a conflict, or a reply outside the single-line format abstains.
    Replies are limited to 256 characters and option keys to 64. Invalid dataset
    keys and operational failures raise.
    """
    numbers = Verifier()
    labels = Verifier(choices=LABELS, extraction="strict")

    @lru_cache(maxsize=32)
    def prepare_options(values):
        if not all(re.fullmatch(NUMBER, value) for value in values):
            raise ValueError("each option must be an integer, decimal or fraction")
        return tuple(numbers.prepare(value) for value in values)

    def reward(completions, completion_ids, ground_truth, option_values, **kwargs):
        scores = []
        for reply, ids, key, values in zip(completions, completion_ids, ground_truth, option_values, strict=True):
            if not isinstance(key, str) or len(key) != 1 or key not in LABELS:
                raise ValueError("ground_truth must be one of A, B, C, D")
            if not isinstance(values, (list, tuple)) or len(values) != len(LABELS):
                raise ValueError("option_values must be an ordered list of four numbers")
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
            if not match:
                scores.append(None)
                continue
            letter, value = match.groups()
            if value is not None:
                result = options[LABELS.index(letter)].verify(value)
                if result.equivalent is not True:
                    scores.append(default_ungraded(result) if result.equivalent is None else None)
                    continue
            result = labels.verify(key, letter)
            scores.append(default_ungraded(result) if result.equivalent is None else float(result.equivalent))
        return scores

    return reward
