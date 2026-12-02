# Grade a Hugging Face Dataset

Use `grade_dataset` to add a verdict to every row of a dataset split. It takes two text columns and one grading rule. The result keeps row order, identifiers, source columns and the dataset's display format.

With Rust and a native linker installed, run this in the VeriMath checkout.

~~~sh
python -m pip install ".[datasets]"
~~~

You can also use the public RC33 wheel. Follow the public install, run `python -m pip install "datasets==5.2.0"`, and save `hf_datasets.py` beside your script. In the example below, change the import to `from hf_datasets import grade_dataset`. The installed wheel determines which mathematics and answer formats the grader supports. [Public install](../README.md#get-your-first-verdict) · [Download the adapter](https://raw.githubusercontent.com/hsreika/VeriMath/main/python/verimath/hf_datasets.py)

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

## Review the source keys

Before treating a choice letter as ground truth, check whether the same question appears with reordered options. On AQuA, two copies of a rectangle problem both name B, but one B is the breadth and the other is the requested length. A separate Polars example compares the selected option texts and identifies the original rows for review. [Review keys across Parquet files](../benchmarks/choice-key-review.md#run-the-review)

## Reuse a graded split

For a disk-backed dataset with caching enabled, repeating the same call reopens the saved Arrow result. Changing a grading rule or upgrading VeriMath produces a separate result. To retry a cached timeout or test a local engine edit at the same version, pass a new `cache_revision` such as `"review-2"`. Earlier results can stay open. Two processes using the adapter on the same local cache coordinate the first write. [How Datasets fingerprints cache entries](https://huggingface.co/docs/datasets/en/about_cache)

The defaults are 128 rows per map batch and one native grading worker. Set `batch_size`, `workers` or the Datasets process count `num_proc` for a different workload. The one-worker default was fastest on the archived GSM8K responses. For an iterable or streaming dataset, pass its answer pairs to `verify_iter`. [Map benchmark and coverage](../benchmarks/dataset-map.md) · [Streaming example](python.md#grading-a-stream-of-pairs)
