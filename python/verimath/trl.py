"""A reward function for TRL trainers that supply a ground_truth column."""
from collections.abc import Callable, Iterable, Iterator, Mapping, Sequence
from functools import lru_cache
from typing import Any, Literal, Protocol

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


def _batches(completions: Iterable[Completion], ground_truth: Iterable[str]) -> Iterator[list[tuple[str, str]]]:
    batch: list[tuple[str, str]] = []
    size = 0
    for expected, completion in zip(ground_truth, completions, strict=True):
        if not isinstance(expected, str):
            raise TypeError("ground_truth must contain text")
        actual = _answer(completion)
        pair_size = _byte_bound(expected) + _byte_bound(actual)
        if batch and (len(batch) == _MAX_BATCH or size + pair_size > _MAX_BATCH_BYTES):
            yield batch
            batch = []
            size = 0
        if pair_size > _MAX_BATCH_BYTES:
            yield [(expected, actual)]
        else:
            batch.append((expected, actual))
            size += pair_size
    if batch:
        yield batch


def _verify_batch(verifier: Verifier, batch: list[tuple[str, str]]) -> list[Result]:
    if len(batch) == 1 and sum(map(_byte_bound, batch[0])) > _MAX_BATCH_BYTES:
        # A single oversized row needs the original operand's diagnostic.
        return [verifier.verify(*batch[0])]
    try:
        return verifier.verify_batch(batch)
    except VerificationError as error:
        return [error.result] * len(batch)


def _score(result: Result, on_ungraded: Callable[[Result], Score]) -> Score:
    decision = result.equivalent
    return on_ungraded(result) if decision is None else float(decision)


def _fixed_scores(verifier: Verifier, on_ungraded: Callable[[Result], Score],
                  completions: Iterable[Completion], ground_truth: Iterable[str]) -> list[Score]:
    return [_score(result, on_ungraded) for batch in _batches(completions, ground_truth)
            for result in _verify_batch(verifier, batch)]


def make_reward(on_ungraded: Callable[[Result], Score] = default_ungraded, *,
                variable: str | None = None, choices: str | None = None,
                abs_tol: str | None = None, unit: str | None = None, require_unit: bool = False,
                answer_type: Literal["auto", "interval", "ratio", "tuple", "set"] | None = None,
                extraction: Literal["strict", "completion", "final_line", "gsm8k"] = "completion") -> RewardFunction:
    """Create a GRPO-compatible reward callback for text or assistant messages.

    Correct and incorrect answers earn 1.0 and 0.0 respectively. on_ungraded
    receives the original structured diagnostic for every other outcome.
    """
    verifier = Verifier(extraction=extraction, variable=variable, choices=choices,
                        answer_type=answer_type, abs_tol=abs_tol, unit=unit, require_unit=require_unit)

    def reward(completions: Iterable[Completion], ground_truth: Iterable[str],
               **kwargs: object) -> list[Score]:
        return _fixed_scores(verifier, on_ungraded, completions, ground_truth)

    return reward


# TRL reserves 'completion' for generated text. Use 'extraction' in datasets.
_SETTINGS = ("variable", "answer_type", "choices", "unit", "abs_tol", "require_unit", "extraction")
_Setting = str | bool | None


def _column(name: str, values: object) -> Iterator[_Setting]:
    if isinstance(values, (str, bytes, Mapping)) or not isinstance(values, Iterable):
        raise TypeError(f"{name} must be a column with one value per completion")
    kind = bool if name == "require_unit" else str
    for row, value in enumerate(values, 1):
        if value is not None and not isinstance(value, kind):
            raise TypeError(f"{name} at row {row} must be {kind.__name__} or None")
        # The longest valid rubric field is the 256-character decimal tolerance.
        if isinstance(value, str) and len(value) > 256:
            raise ValueError(f"{name} at row {row} exceeds 256 characters")
        yield value


def make_reward_from_columns(on_ungraded: Callable[[Result], Score] = default_ungraded, *,
                             workers: int = 1) -> RewardFunction:
    """Read each question's grading settings from TRL dataset columns.

    Use variable, answer_type, choices, unit, abs_tol, require_unit or extraction.
    Null entries use the ordinary completion grader's defaults. Invalid settings
    raise an error identifying the row. Scores and diagnostics keep input order.
    workers controls threads per cached verifier. The default runs on the calling thread.
    """
    default = Verifier(extraction="completion", workers=workers)

    @lru_cache(maxsize=16)
    def configured(settings: tuple[tuple[str, _Setting], ...]) -> Verifier:
        if not settings:
            return default
        options: dict[str, Any] = {"extraction": "completion", "workers": workers}
        options.update(settings)
        return Verifier(**options)

    def reward(completions: Iterable[Completion], ground_truth: Iterable[str],
               **kwargs: object) -> list[Score]:
        names = tuple(name for name in _SETTINGS if name in kwargs)
        if not names:
            return _fixed_scores(default, on_ungraded, completions, ground_truth)
        columns = zip(*(_column(name, kwargs[name]) for name in names), strict=True)
        scores: list[Score] = []
        for batch in _batches(completions, ground_truth):
            groups: dict[tuple[_Setting, ...], list[int]] = {}
            for index in range(len(batch)):
                values = next(columns, None)
                if values is None:
                    raise ValueError(f"grading columns ended before row {len(scores) + index + 1}")
                groups.setdefault(values, []).append(index)
            ordered: dict[int, Result] = {}
            for values, indices in groups.items():
                try:
                    verifier = configured(tuple((k, v) for k, v in zip(names, values, strict=True) if v is not None))
                except (TypeError, ValueError) as error:
                    raise ValueError(f"invalid grading settings at row {len(scores) + indices[0] + 1}: {error}") from error
                pairs = batch if len(indices) == len(batch) else [batch[i] for i in indices]
                ordered.update(zip(indices, _verify_batch(verifier, pairs), strict=True))
            scores.extend(_score(ordered[i], on_ungraded) for i in range(len(batch)))
        if next(columns, None) is not None:
            raise ValueError("grading columns have more entries than completions")
        return scores

    return reward
