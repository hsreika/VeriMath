"""Ordered grading for one-pass Python datasets."""
from collections.abc import Iterable, Iterator
from typing import TYPE_CHECKING, TypeVar

from ._native import _MAX_BATCH, _MAX_BATCH_BYTES

if TYPE_CHECKING:
    from . import Result, Verifier
else:
    from ._native import Result, Verifier

_Row = TypeVar("_Row")


def _byte_bound(text: str) -> int:
    # CPython stores the ASCII flag. Avoid encoding long text or unpaired surrogates.
    length = str.__len__(text)
    return length if str.isascii(text) else 4 * length


def _sized_batches(rows: Iterable[tuple[_Row, int]], max_pairs: int) -> Iterator[list[_Row]]:
    source = iter(rows)
    batch: list[_Row] = []
    size = 0
    while True:
        try:
            row, pair_size = next(source)
        except StopIteration:
            break
        except Exception:
            if batch:
                yield batch
            raise
        if batch and size + pair_size > _MAX_BATCH_BYTES:
            yield batch
            batch = []
            size = 0
        batch.append(row)
        size += pair_size
        if len(batch) == max_pairs or size >= _MAX_BATCH_BYTES:
            yield batch
            batch = []
            size = 0
    if batch:
        yield batch


def _batches(pairs: Iterable[tuple[str, str]], max_pairs: int) -> Iterator[list[tuple[str, str]]]:
    def sized() -> Iterator[tuple[tuple[str, str], int]]:
        for row, pair in enumerate(pairs, 1):
            if (not isinstance(pair, (tuple, list)) or len(pair) != 2
                    or not isinstance(pair[0], str) or not isinstance(pair[1], str)):
                raise TypeError(f"row {row} must be a pair of strings (expected, actual)")
            expected, actual = pair
            yield (expected, actual), _byte_bound(expected) + _byte_bound(actual)
    return _sized_batches(sized(), max_pairs)


def _grade_batch(verifier: Verifier, batch: list[tuple[str, str]]) -> list[Result]:
    if len(batch) == 1 and sum(map(_byte_bound, batch[0])) > _MAX_BATCH_BYTES:
        # Preserve the offending operand's diagnostic, including reference precedence.
        return [verifier.verify(*batch[0])]
    return verifier.verify_batch(batch)


def verify_iter(pairs: Iterable[tuple[str, str]], *, verifier: Verifier | None = None,
                batch_size: int = 128) -> Iterator[Result]:
    """Yield results in input order, grading up to batch_size pairs per native call.

    The input is consumed on demand. Batches also respect the native input-byte
    limit. A malformed pair or a source exception is raised after earlier rows
    have been yielded. A rejected native batch raises VerificationError.
    """
    if type(batch_size) is not int or not 1 <= batch_size <= _MAX_BATCH:
        raise ValueError(f"batch_size must be an integer from 1 to {_MAX_BATCH}")
    if verifier is None:
        verifier = Verifier()
    for batch in _batches(pairs, batch_size):
        yield from _grade_batch(verifier, batch)
