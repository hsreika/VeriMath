"""A reward function for TRL trainers that supply a ground_truth column."""
from collections.abc import Callable, Iterable, Iterator, Mapping, Sequence
from functools import lru_cache
from itertools import groupby
from typing import Any, Literal, Protocol, cast

from . import Result, VerificationError, Verifier
from ._native import _MAX_BATCH, _MAX_BATCH_BYTES, _MAX_REFERENCES
from ._references import OPERATIONAL
from ._stream import _byte_bound, _grade_batch, _sized_batches

Completion = str | Sequence[Mapping[str, str]]
GroundTruth = str | list[str] | tuple[str, ...]
_Pair = tuple[str | tuple[str, ...], str]
Score = float | None


class RewardFunction(Protocol):
    def __call__(self, completions: Iterable[Completion], ground_truth: Iterable[GroundTruth],
                 **kwargs: object) -> list[Score]: ...


def default_ungraded(result: Result) -> Score:
    """Skip ungraded candidates and surface invalid references and operational failures."""
    if result.side == "expected" or result.status in OPERATIONAL:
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


def _rows(completions: Iterable[Completion], ground_truth: Iterable[GroundTruth]) -> Iterator[tuple[_Pair, int]]:
    for row, (expected, completion) in enumerate(zip(ground_truth, completions, strict=True), 1):
        key: str | tuple[str, ...]
        if isinstance(expected, str):
            key, size = expected, _byte_bound(expected)
        else:
            if not isinstance(expected, (list, tuple)):
                raise TypeError(f"ground_truth at row {row} must be text or a list or tuple of reference answers")
            # Snapshot a bounded slice before inspection, including on free-threaded Python.
            prefix = slice(0, _MAX_REFERENCES + 1)
            keys = (tuple(list.__getitem__(expected, prefix)) if isinstance(expected, list)
                    else tuple.__getitem__(expected, prefix))
            if not 1 <= len(keys) <= _MAX_REFERENCES:
                raise ValueError(f"ground_truth at row {row} must contain 1 to {_MAX_REFERENCES} reference answers")
            if not all(isinstance(k, str) for k in keys):
                raise TypeError(f"ground_truth at row {row} must contain text for each reference")
            # Repeated annotations of the same text can use the ordinary native batch.
            first = keys[0]
            first_size = _byte_bound(first)
            if len(keys) == 1 or (first_size * len(keys) <= _MAX_BATCH_BYTES
                                  and all(str.__eq__(first, k) for k in keys[1:])):
                key, size = first, first_size
            else:
                key, size = keys, sum(map(_byte_bound, keys))
        actual = _answer(completion)
        yield (key, actual), size + _byte_bound(actual)


def _scalar_batch(verifier: Verifier, batch: list[tuple[str, str]]) -> list[Result]:
    try:
        return _grade_batch(verifier, batch)
    except VerificationError as error:
        return [error.result] * len(batch)


def _grade_alternatives(verifier: Verifier, rows: Iterator[tuple[tuple[str, ...], str]]) -> Iterator[Result]:
    previous: tuple[str, ...] = ()
    prepared = None
    for keys, actual in rows:
        # Compare stored text even when a str subclass customizes Python equality.
        if prepared is None or len(keys) != len(previous) or any(
                a is not b and not str.__eq__(a, b) for a, b in zip(keys, previous)):
            try:
                prepared = verifier.prepare_any(keys)
            except VerificationError as error:
                yield error.result
                continue
            previous = keys
        yield prepared.verify(actual)[1]


def _verify_batch(verifier: Verifier, batch: list[_Pair]) -> list[Result]:
    if all(isinstance(key, str) for key, _ in batch):
        return _scalar_batch(verifier, cast(list[tuple[str, str]], batch))
    results = []
    for scalar, group in groupby(batch, key=lambda pair: isinstance(pair[0], str)):
        if scalar:
            results.extend(_scalar_batch(verifier, list(cast(Iterator[tuple[str, str]], group))))
        else:
            results.extend(_grade_alternatives(verifier, cast(Iterator[tuple[tuple[str, ...], str]], group)))
    return results


def _score(result: Result, on_ungraded: Callable[[Result], Score]) -> Score:
    decision = result.equivalent
    return on_ungraded(result) if decision is None else float(decision)


def _fixed_scores(verifier: Verifier, on_ungraded: Callable[[Result], Score],
                  completions: Iterable[Completion], ground_truth: Iterable[GroundTruth]) -> list[Score]:
    return [_score(result, on_ungraded) for batch in _sized_batches(_rows(completions, ground_truth), _MAX_BATCH)
            for result in _verify_batch(verifier, batch)]


def make_reward(on_ungraded: Callable[[Result], Score] = default_ungraded, *,
                variable: str | None = None, choices: str | None = None, assignments: str | None = None, variables: str | None = None,
                abs_tol: str | None = None, unit: str | None = None, require_unit: bool = False,
                answer_type: Literal["auto", "complex", "count", "interval", "linear_factorization", "matrix", "mixed_number", "periodic", "ratio", "rational_function", "tuple", "tuple_set", "set"] | None = None,
                extraction: Literal["strict", "completion", "final_line", "gsm8k"] = "completion") -> RewardFunction:
    """Create a GRPO-compatible reward callback for text or assistant messages.

    A ground_truth entry can be text or a list of acceptable answer strings.
    Correct and incorrect answers earn 1.0 and 0.0 respectively. on_ungraded
    receives the original structured diagnostic for every other outcome.
    """
    verifier = Verifier(extraction=extraction, variable=variable, choices=choices, assignments=assignments, variables=variables,
                        answer_type=answer_type, abs_tol=abs_tol, unit=unit, require_unit=require_unit)

    def reward(completions: Iterable[Completion], ground_truth: Iterable[GroundTruth],
               **kwargs: object) -> list[Score]:
        return _fixed_scores(verifier, on_ungraded, completions, ground_truth)

    return reward


# TRL reserves 'completion' for generated text. Use 'extraction' in datasets.
_SETTINGS = ("variable", "answer_type", "choices", "assignments", "variables", "unit", "abs_tol", "require_unit", "extraction")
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

    Use variable, answer_type, choices, assignments, variables, unit, abs_tol, require_unit or extraction.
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

    def reward(completions: Iterable[Completion], ground_truth: Iterable[GroundTruth],
               **kwargs: object) -> list[Score]:
        names = tuple(name for name in _SETTINGS if name in kwargs)
        if not names:
            return _fixed_scores(default, on_ungraded, completions, ground_truth)
        columns = zip(*(_column(name, kwargs[name]) for name in names), strict=True)
        scores: list[Score] = []
        for batch in _sized_batches(_rows(completions, ground_truth), _MAX_BATCH):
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
