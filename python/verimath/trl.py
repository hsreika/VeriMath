"""A reward function for TRL trainers that supply a ground_truth column."""
from collections.abc import Callable, Iterable, Mapping, Sequence
from typing import Literal, Protocol

from . import Result, VerificationError, Verifier
from ._native import _MAX_BATCH, _MAX_BATCH_BYTES

Completion = str | Sequence[Mapping[str, str]]
Score = float | None


class RewardFunction(Protocol):
    def __call__(self, completions: Iterable[Completion], ground_truth: Iterable[str],
                 **kwargs: object) -> list[Score]: ...


def default_ungraded(result: Result) -> Score:
    """Skip ungraded candidates and surface invalid references and operational failures."""
    if result.side == "expected" or result.status in {
        "timeout", "resource_limit_exceeded", "cancelled", "internal_execution_failure"
    }:
        raise RuntimeError(f"reward verification failed ({result.side}): {result.message}")
    return None


def _answer(completion: Completion) -> str:
    if isinstance(completion, str):
        return completion
    if not completion or completion[-1].get("role") != "assistant":
        raise ValueError("expected a final assistant message")
    content = completion[-1].get("content")
    if not isinstance(content, str):
        raise TypeError("the final assistant message must contain text")
    return content


def _byte_bound(text: str) -> int:
    # CPython already knows whether the string is ASCII. Avoid making a UTF-8
    # copy of a long completion or encoding a surrogate before native grading.
    return len(text) if text.isascii() else 4 * len(text)


def make_reward(on_ungraded: Callable[[Result], Score] = default_ungraded, *,
                variable: str | None = None, choices: str | None = None,
                abs_tol: str | None = None, unit: str | None = None, require_unit: bool = False,
                answer_type: Literal["auto", "interval", "tuple", "set"] | None = None,
                extraction: Literal["strict", "completion", "final_line"] = "completion") -> RewardFunction:
    """Create a GRPO-compatible reward callback for text or assistant messages.

    Correct and incorrect answers earn 1.0 and 0.0 respectively. on_ungraded
    receives the original structured diagnostic for every other outcome.
    """
    verifier = Verifier(extraction=extraction, variable=variable, choices=choices,
                        answer_type=answer_type, abs_tol=abs_tol, unit=unit, require_unit=require_unit)

    def score(result: Result) -> Score:
        decision = result.equivalent
        return on_ungraded(result) if decision is None else float(decision)

    def reward(completions: Iterable[Completion], ground_truth: Iterable[str],
               **kwargs: object) -> list[Score]:
        scores: list[Score] = []
        batch: list[tuple[str, str]] = []
        size = 0

        def flush() -> None:
            try:
                results = verifier.verify_batch(batch)
            except VerificationError as error:
                scores.extend(on_ungraded(error.result) for _ in batch)
            else:
                scores.extend(score(result) for result in results)
            batch.clear()

        for expected, completion in zip(ground_truth, completions, strict=True):
            if not isinstance(expected, str):
                raise TypeError("ground_truth must contain text")
            actual = _answer(completion)
            pair_size = _byte_bound(expected) + _byte_bound(actual)
            if batch and (len(batch) == _MAX_BATCH or size + pair_size > _MAX_BATCH_BYTES):
                flush()
                size = 0
            if pair_size > _MAX_BATCH_BYTES:
                # Preserve the failing operand's diagnostic for a single large row.
                scores.append(score(verifier.verify(expected, actual)))
            else:
                batch.append((expected, actual))
                size += pair_size
        if batch:
            flush()
        return scores

    return reward
