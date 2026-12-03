# Grade a Hugging Face Dataset

Use `grade_dataset` to compare submissions with a single key or several accepted answers. You can apply a common rule or select trusted columns that describe each question's rule. The result keeps row order, identifiers, source columns and the dataset's display format.

The RC58 Python wheel includes the adapter. Install it with the Datasets dependency in your Python environment.

~~~sh
python -m pip install -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.58 "verimath[datasets]==0.1.0rc58"
~~~

If you have a project pinned to RC33, install `datasets==5.2.0` and save the standalone adapter beside your script. Change the import below to `from hf_datasets import grade_dataset`. [Download the RC33-compatible adapter](https://raw.githubusercontent.com/hsreika/VeriMath/v0.1.0-rc.54/python/verimath/hf_datasets.py)

## Grade a split with per-question rules

Two questions can have the same numeric answer while only one asks the student to include a unit. With the public RC58 wheel installed, save `hf_datasets.py` beside your script and use the import below. RC59 source installs also expose this function as `verimath.hf_datasets.grade_dataset`. [Download the standalone adapter for RC58](https://raw.githubusercontent.com/hsreika/VeriMath/main/python/verimath/hf_datasets.py)

~~~python
from datasets import Dataset
from hf_datasets import grade_dataset

rows = Dataset.from_dict({
    "expected": ["2", "2", "2"],
    "actual": ["2", "2", "200 cm"],
    "question_unit": ["m", "m", "m"],
    "needs_label": [False, True, True],
})
graded = grade_dataset(rows, rubric_columns={
    "unit": "question_unit",
    "require_unit": "needs_label",
})
print([v["equivalent"] for v in graded["verdict"]])
# [True, None, True]
~~~

The second answer goes to review because it omits the required unit. The third earns credit because 200 cm equals 2 m. With `alternatives=True`, the same rule is applied to all accepted keys on that row.

Map any of `answer_type`, `choices`, `variable`, `unit`, `require_unit`, `abs_tol`, `extraction` or `completion` to columns supplied by the question author. Only named columns control grading. A null cell inherits the corresponding fixed option. Supply booleans for `require_unit` and `completion`, and text for the other settings, including tolerances such as `"0.01"`. A row can override a fixed extraction mode with either `completion` or `extraction`. Setting both on one row raises an error with its zero-based index. For mixed domains such as units and choices, put the domain settings in nullable columns. Worker counts and resource limits apply to the whole call. [Field replay and recording](../benchmarks/dataset-map.md#per-question-rules)

## Grade the AQuA test split

AQuA includes a reference option and an annotated rationale for each question. This example reads the original columns, grades the declared final choice and saves the graded dataset.

~~~python
from datasets import load_dataset
from verimath.hf_datasets import grade_dataset

questions = load_dataset(
    "deepmind/aqua_rat", "raw", split="test",
    revision="33301c6a050c96af81f63cad5562cb5363e88971",
)
graded = grade_dataset(
    questions, expected="correct", actual="rationale",
    choices="ABCDE", completion=True,
)
print(graded[1]["verdict"]["status"])  # equivalent
graded.save_to_disk("graded-aqua")
~~~

Using this example, RC42 decides 197 of 254 test rationales. RC33 with the standalone adapter decides 105. The later engine also recognizes endings such as `Answer D` and `The correct option is C.`. [Comparison and coverage](../benchmarks/choice-records.md)

By default the inputs are `expected` and `actual`, and the new column is `verdict`. Use `column="grade"` to choose another unused name. Each verdict contains `status`, `equivalent`, `message`, `side`, `offset` and `witness`. A match gives `True`, a difference gives `False`, and a row needing review gives `None`. Check the status and diagnostic before assigning a reward. A missing input column raises an error with its name. A null or non-text value identifies the operand and its zero-based row index. [Verdict statuses and grader settings](python.md) · [Dataset card](https://huggingface.co/datasets/deepmind/aqua_rat)

## Grade several accepted answers

Pass `alternatives=True` when **any one** of the strings in the key column earns credit. Supply 1–64 strings per row and a single submission string. RC51 includes this option. The downloadable adapter also works with the public RC33 wheel.

For example, a box problem has two valid surface areas in square centimeters. The alternatives are two acceptable answers to one question. A question asking students to give both areas would instead use one set-valued key. [Box dimensions and calculation](../benchmarks/metric-area.md#a-single-key-misses-a-possible-area)

~~~python
from datasets import Dataset
from verimath.hf_datasets import grade_dataset

rows = Dataset.from_dict({
    "accepted": [["22", "94"]] * 3,
    "response": ["Final answer: 22", "Final answer: 94", "Final answer: 95"],
})
graded = grade_dataset(
    rows, expected="accepted", actual="response", alternatives=True, completion=True,
)
print([(v["reference_index"], v["equivalent"]) for v in graded["verdict"]])
# [(1, True), (2, True), (1, False)]
~~~

`reference_index` starts at one. The grader validates all keys before awarding credit. A malformed key yields an ungraded verdict with its index and a diagnostic on the expected side. If no key matches, the first undecided comparison takes precedence over a mismatch. Empty lists and non-text list members are dataset format errors and identify the zero-based input row. `num_proc` can distribute list-valued rows across map processes. [Key-selection policy](python.md#reusing-several-accepted-answers) · [Dataset replay and recording](../benchmarks/dataset-map.md#several-accepted-answers)

## Review the source keys

Before treating a choice letter as ground truth, check whether the same question appears with reordered options. On AQuA, two copies of a rectangle problem both name B, but one B is the breadth and the other is the requested length. A separate Polars example compares the selected option texts and identifies the original rows for review. [Review keys across Parquet files](../benchmarks/choice-key-review.md#run-the-review)

## Reuse a graded split

For a disk-backed dataset with caching enabled, repeating the same call reopens the saved Arrow result. Changing a grading rule or upgrading VeriMath produces a separate result. To retry a cached timeout or test a local engine edit at the same version, pass a new `cache_revision` such as `"review-2"`. Earlier results can stay open. Two processes using the adapter on the same local cache coordinate the first write. [How Datasets fingerprints cache entries](https://huggingface.co/docs/datasets/en/about_cache)

The defaults are 128 rows per map batch and one native grading worker. Set `batch_size`, `workers` or the Datasets process count `num_proc` for a different workload. The one-worker default was fastest on the archived GSM8K responses. For an iterable or streaming dataset, pass its answer pairs to `verify_iter`. [Map benchmark and coverage](../benchmarks/dataset-map.md) · [Streaming example](python.md#grading-a-stream-of-pairs)
