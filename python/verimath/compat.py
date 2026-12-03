"""Migration helpers for Math-Verify reward code that still has its original text."""
from collections.abc import Iterable

from . import Result, Verifier
from ._references import OPERATIONAL
from .trl import Completion, Score, make_reward

_grader = Verifier(extraction="completion", workers=1)


class UndecidedError(ValueError):
    """A Boolean comparison was requested, but the verifier could not decide."""

    def __init__(self, result: Result) -> None:
        self.result = result
        super().__init__(f"{result.status}: {result.message}")


def compare(gold: str, target: str) -> Result:
    """Compare the original answer key and completion, preserving the native diagnostic."""
    if not isinstance(gold, str) or not isinstance(target, str):
        raise TypeError("pass the original gold and target strings before math_verify.parse")
    return _grader.verify(gold, target)


def verify(gold: str, target: str) -> bool:
    """Return a proven decision, or raise UndecidedError with its structured result."""
    result = compare(gold, target)
    if result.equivalent is None:
        raise UndecidedError(result)
    return result.equivalent


def _skip_ungraded(result: Result) -> None:
    if result.status in OPERATIONAL:
        raise UndecidedError(result)
    return None


_reward = make_reward(on_ungraded=_skip_ungraded)


def accuracy_reward(completions: Iterable[Completion], solution: Iterable[str], **kwargs: object) -> list[Score]:
    """OpenR1/TRL reward signature. Skip undecided math and surface operational failures."""
    return _reward(completions, solution, **kwargs)
