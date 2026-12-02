"""Select a verdict for a question with several acceptable reference answers."""
from collections.abc import Iterable

from . import Result, VerificationError, Verifier

OPERATIONAL = {"resource_limit_exceeded", "timeout", "cancelled", "internal_execution_failure"}


def grade_references(verifier: Verifier, keys: Iterable[str], actual: str) -> tuple[int, Result]:
    references = []
    for index, key in enumerate(keys, 1):
        try:
            references.append(verifier.prepare(key))
        except VerificationError as error:
            return index, error.result
    if not references:
        raise ValueError("VeriMath requires at least one reference answer")

    selected: tuple[int, Result] | None = None
    for index, reference in enumerate(references, 1):
        result = reference.verify(actual)
        if result.status in OPERATIONAL or result.equivalent is True:
            return index, result
        if selected is None or (selected[1].equivalent is False and result.equivalent is None):
            selected = index, result
    assert selected is not None
    return selected
