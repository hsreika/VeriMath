"""A file-based custom reward for veRL's naive reward manager."""
from functools import lru_cache

from verimath import Verifier
from verimath.trl import default_ungraded


@lru_cache(maxsize=8)
def _verifier(variable, choices, answer_type):
    return Verifier(completion=True, workers=1, variable=variable, choices=choices,
                    answer_type=answer_type)


def compute_score(data_source, solution_str, ground_truth, extra_info=None, *,
                  ungraded_score=None, variable=None, choices=None, answer_type=None):
    """Use the run's rubric. A numeric fallback applies only to ungraded submissions."""
    if ungraded_score is not None and (
        type(ungraded_score) not in (int, float) or not 0 <= ungraded_score <= 1
    ):
        raise ValueError("ungraded_score must be a number between 0 and 1")

    result = _verifier(variable, choices, answer_type).verify(ground_truth, solution_str)
    if result.equivalent is None:
        default_ungraded(result)  # Raises on an invalid key or operational failure.
        if ungraded_score is None:
            raise ValueError(f"ungraded submission ({result.status}): {result.message}")
        score = float(ungraded_score)
    else:
        score = float(result.equivalent)
    return {"score": score, "verimath_status": result.status,
            "verimath_decided": result.equivalent is not None}
