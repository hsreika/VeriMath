"""A file-based custom reward for veRL's naive reward manager."""
from functools import lru_cache

from verimath import VerificationError, Verifier
from verimath.trl import default_ungraded


@lru_cache(maxsize=8, typed=True)
def _verifier(variable, choices, answer_type, unit, require_unit, abs_tol, extraction, assignments=None, variables=None):
    # Keep the original fixed-policy callback usable with its RC14 wheel.
    options = {"completion": True} if extraction == "completion" else {"extraction": extraction}
    if variables is not None:
        options["variables"] = variables
    if assignments is not None:
        options["assignments"] = assignments
    if unit is not None or require_unit:
        options.update(unit=unit, require_unit=require_unit)
    if abs_tol is not None:
        options["abs_tol"] = abs_tol
    return Verifier(workers=1, variable=variable, choices=choices, answer_type=answer_type, **options)


def compute_score(data_source, solution_str, ground_truth, extra_info=None, *,
                  ungraded_score=None, variable=None, choices=None, answer_type=None,
                  unit=None, require_unit=False, abs_tol=None, extraction="completion",
                  include_reference_index=False, assignments=None, variables=None):
    """Use the run's rubric. A numeric fallback applies only to ungraded submissions."""
    if ungraded_score is not None and (
        type(ungraded_score) not in (int, float) or not 0 <= ungraded_score <= 1
    ):
        raise ValueError("ungraded_score must be a number between 0 and 1")
    if type(include_reference_index) is not bool:
        raise ValueError("include_reference_index must be a boolean")

    grader = _verifier(variable, choices, answer_type, unit, require_unit, abs_tol, extraction, assignments, variables)
    index = 1
    if isinstance(ground_truth, (list, tuple)):
        try:
            keys = grader.prepare_any(ground_truth)
        except VerificationError as error:
            failed = error.result
            raise RuntimeError(f"reference {error.reference_index} ({failed.side}): "
                               f"{failed.status}: {failed.message}") from error
        index, result = keys.verify(solution_str)
    else:
        result = grader.verify(ground_truth, solution_str)
    if result.equivalent is None:
        default_ungraded(result)  # Raises on an invalid key or operational failure.
        if ungraded_score is None:
            raise ValueError(f"ungraded submission ({result.status}): {result.message}")
        score = float(ungraded_score)
    else:
        score = float(result.equivalent)
    details = {"score": score, "verimath_status": result.status,
               "verimath_decided": result.equivalent is not None}
    if include_reference_index:
        details["verimath_reference_index"] = index
    return details


def compute_score_from_rubric(data_source, solution_str, ground_truth, extra_info=None, *,
                              ungraded_score=None, include_reference_index=False):
    """Read the expected answer and its grading options from reward_model.ground_truth."""
    if not isinstance(ground_truth, dict) or not isinstance(ground_truth.get("expected"), (str, list, tuple)):
        raise ValueError("ground_truth must be an object with an expected answer string or list of answers")
    settings = {}
    for key, value in ground_truth.items():
        if key == "expected":
            continue
        if key not in ("variable", "choices", "assignments", "variables", "answer_type", "unit", "require_unit", "abs_tol", "extraction"):
            raise ValueError(f"unknown ground_truth field: {key}")
        if value is None:  # Parquet struct columns fill absent fields with null.
            continue
        if key == "require_unit":
            if not isinstance(value, bool):
                raise ValueError("require_unit must be a boolean")
        elif not isinstance(value, str) or len(value) > 256:
            raise ValueError(f"{key} must be a string of at most 256 characters")
        settings[key] = value
    return compute_score(data_source, solution_str, ground_truth["expected"], ungraded_score=ungraded_score,
                         include_reference_index=include_reference_index, **settings)
