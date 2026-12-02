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

    if len(references) == 1:
        return 1, references[0].verify(actual)
    return verifier._verify_prepared_any(references, actual)
