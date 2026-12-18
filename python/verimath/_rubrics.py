"""Validation shared by the optional table adapters, independent of their dependencies."""
from collections.abc import Mapping


RULE_TYPES = {"answer_type": str, "choices": str, "assignments": str, "variables": str, "variable": str, "unit": str,
              "require_unit": bool, "abs_tol": str, "extraction": str, "completion": bool}


def rule_columns(mapping, column_names):
    if mapping is None:
        return ()
    if not isinstance(mapping, Mapping):
        raise TypeError("rubric_columns must map grading settings to dataset column names")
    for name, column in mapping.items():
        if name not in RULE_TYPES:
            raise ValueError(f"unknown per-row grading setting {name!r}")
        if not isinstance(column, str) or column not in column_names:
            raise ValueError(f"missing rubric column {column!r} for {name!r}")
    return tuple(sorted(mapping.items()))


def validate_values(fields, values, index):
    for (name, source), value in zip(fields, values, strict=True):
        if value is None:
            continue
        if not isinstance(value, RULE_TYPES[name]):
            raise TypeError(f"{source!r} at dataset index {index} must be "
                            f"{RULE_TYPES[name].__name__} or None for {name}")
        if isinstance(value, str) and len(value) > 256:
            raise ValueError(f"{source!r} at dataset index {index} exceeds 256 characters")
