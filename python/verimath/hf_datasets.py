"""Grade a Hugging Face Dataset against text or lists of acceptable answers."""
from contextlib import AbstractContextManager, nullcontext
from importlib.metadata import version
from pathlib import Path
from typing import Any

from datasets import Dataset, Features, Value, is_caching_enabled
from datasets.fingerprint import Hasher
from filelock import FileLock

from verimath import VerificationError, Verifier, verify_iter


_VERDICT = {
    "status": Value("string"),
    "equivalent": Value("bool"),
    "message": Value("string"),
    "side": Value("string"),
    "offset": Value("int64"),
    "witness": Value("string"),
}


class _GradeBatch:
    feature = _VERDICT

    def __init__(self, column: str, options: dict[str, Any], revision: tuple[str, str | None]):
        self.column = column
        self.options = options
        self.revision = revision
        self.verifier = Verifier(**options)

    def __reduce__(self):
        # Datasets fingerprints this callable and sends it to map workers.
        # Each process recreates the grader from the same plain configuration.
        return type(self), (self.column, self.options, self.revision)

    def __call__(self, keys, answers, indices):
        def pairs():
            for key, answer, index in zip(keys, answers, indices, strict=True):
                if isinstance(key, (list, tuple)):
                    raise TypeError(f"expected operand at dataset index {index} must be text; "
                                    "use alternatives=True if any one listed answer is acceptable")
                if not isinstance(key, str) or not isinstance(answer, str):
                    operand = "expected" if not isinstance(key, str) else "actual"
                    raise TypeError(f"{operand} operand at dataset index {index} must be text")
                yield key, answer

        return {self.column: [{name: getattr(result, name) for name in _VERDICT}
                              for result in verify_iter(pairs(), verifier=self.verifier)]}


class _GradeAlternatives(_GradeBatch):
    feature = {**_VERDICT, "reference_index": Value("int64")}

    def grade(self, keys, actual):
        if hasattr(self.verifier, "prepare_any"):
            try:
                return self.verifier.prepare_any(keys).verify(actual)
            except VerificationError as error:
                return error.reference_index, error.result

        # The standalone adapter also runs on the public RC33 wheel. Prepare
        # every key first, including invalid ones after a possible match.
        if not isinstance(keys, (list, tuple)):
            raise TypeError("expected a list or tuple of reference answers")
        if not 1 <= len(keys) <= 64:
            raise ValueError("expected 1 to 64 reference answers")
        refs = []
        for index, key in enumerate(keys, 1):
            if not isinstance(key, str):
                raise TypeError(f"reference {index} must be text")
            try:
                refs.append(self.verifier.prepare(key))
            except VerificationError as error:
                return index, error.result
        selected = None
        for index, ref in enumerate(refs, 1):
            result = ref.verify(actual)
            if result.equivalent is True or result.status in (
                    "timeout", "cancelled", "resource_limit_exceeded", "internal_execution_failure"):
                return index, result
            if selected is None or (selected[1].equivalent is False and result.equivalent is None):
                selected = index, result
        return selected

    def __call__(self, keys, answers, indices):
        grades = []
        for refs, answer, row in zip(keys, answers, indices, strict=True):
            if not isinstance(answer, str):
                raise TypeError(f"actual operand at dataset index {row} must be text")
            try:
                index, result = self.grade(refs, answer)
            except (TypeError, ValueError) as error:
                raise type(error)(f"expected operand at dataset index {row}: {error}") from error
            verdict = {name: getattr(result, name) for name in _VERDICT}
            verdict["reference_index"] = index
            grades.append(verdict)
        return {self.column: grades}


def grade_dataset(dataset: Dataset, *, expected: str = "expected", actual: str = "actual",
                  alternatives: bool = False, column: str = "verdict", batch_size: int = 128,
                  workers: int = 1, num_proc: int | None = None,
                  cache_revision: str | None = None, **verifier_options: Any) -> Dataset:
    """Append a typed verdict column, keeping the original rows, columns and order.

    With alternatives=True, expected names a column of 1–64 accepted strings
    per row. The verdict also records the selected one-based reference_index.
    The actual column always contains submission text. Additional keywords configure
    a Verifier shared across batches in each map process. workers defaults to one
    native grading thread per process. A disk-backed Dataset can reuse grades for
    the same inputs, settings and engine version. Set a new cache_revision to
    regrade while keeping an earlier result open.
    """
    if not isinstance(dataset, Dataset):
        raise TypeError("grade_dataset requires a Hugging Face Dataset split")
    for name in (expected, actual):
        if name not in dataset.column_names:
            raise ValueError(f"missing input column {name!r}")
    if not isinstance(column, str) or not column or column in dataset.column_names:
        raise ValueError(f"choose a nonempty, unused verdict column name (got {column!r})")
    if type(batch_size) is not int or batch_size < 1:
        raise ValueError("batch_size must be a positive integer")
    if num_proc is not None and (type(num_proc) is not int or num_proc < 1):
        raise ValueError("num_proc must be a positive integer")
    if cache_revision is not None and not isinstance(cache_revision, str):
        raise TypeError("cache_revision must be a string")
    if type(alternatives) is not bool:
        raise TypeError("alternatives must be a boolean")
    mapper_type = _GradeAlternatives if alternatives else _GradeBatch
    mapper = mapper_type(column, {"workers": workers, **verifier_options}, (version("verimath"), cache_revision))
    if len(dataset) == 0:
        return dataset.add_column(column, [], feature=mapper.feature)

    # Grade stored strings even if the caller displays examples as tensors or Arrow.
    source = dataset.with_format(None)
    guard: AbstractContextManager = nullcontext()
    if source.cache_files and is_caching_enabled():
        # Coordinate readers with the process writing this rubric's Arrow cache.
        # Datasets chooses the cache file in the first backing file's directory.
        identity = Hasher.hash((source._fingerprint, expected, actual, mapper))
        guard = FileLock(Path(source.cache_files[0]["filename"]).with_name(f"verimath-{identity}.lock"))
    with guard:
        graded = source.map(mapper, batched=True, batch_size=batch_size, with_indices=True,
                            input_columns=[expected, actual], num_proc=num_proc,
                            features=Features({**source.features, column: mapper.feature}), desc="Grading answers")
    fmt = dataset.format
    return graded.with_format(fmt["type"], columns=[*fmt["columns"], column],
                              output_all_columns=fmt["output_all_columns"], **fmt["format_kwargs"])
