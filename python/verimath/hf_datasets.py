"""Grade text columns in a Hugging Face Dataset using one rubric."""
from contextlib import AbstractContextManager, nullcontext
from importlib.metadata import version
from pathlib import Path
from typing import Any

from datasets import Dataset, Features, Value, is_caching_enabled
from datasets.fingerprint import Hasher
from filelock import FileLock

from verimath import Verifier, verify_iter


_VERDICT = {
    "status": Value("string"),
    "equivalent": Value("bool"),
    "message": Value("string"),
    "side": Value("string"),
    "offset": Value("int64"),
    "witness": Value("string"),
}


class _GradeBatch:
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
                if not isinstance(key, str) or not isinstance(answer, str):
                    operand = "expected" if not isinstance(key, str) else "actual"
                    raise TypeError(f"{operand} operand at dataset index {index} must be text")
                yield key, answer

        return {self.column: [{name: getattr(result, name) for name in _VERDICT}
                              for result in verify_iter(pairs(), verifier=self.verifier)]}


def grade_dataset(dataset: Dataset, *, expected: str = "expected", actual: str = "actual",
                  column: str = "verdict", batch_size: int = 128, workers: int = 1, num_proc: int | None = None,
                  cache_revision: str | None = None, **verifier_options: Any) -> Dataset:
    """Append a typed verdict column, keeping the original rows, columns and order.

    expected and actual name the stored text columns. Additional keywords configure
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
    mapper = _GradeBatch(column, {"workers": workers, **verifier_options}, (version("verimath"), cache_revision))
    if len(dataset) == 0:
        return dataset.add_column(column, [], feature=_VERDICT)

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
                            features=Features({**source.features, column: _VERDICT}), desc="Grading answers")
    fmt = dataset.format
    return graded.with_format(fmt["type"], columns=[*fmt["columns"], column],
                              output_all_columns=fmt["output_all_columns"], **fmt["format_kwargs"])
