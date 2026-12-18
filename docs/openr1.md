# Grade an OpenR1 Parquet shard

Use the optional OpenR1 importer on a local `OpenR1-Math-220k` Parquet shard. By default it exports the first response to each question. Install VeriMath from PyPI using the quick start, then add PyArrow to the same environment. [Public wheel installation](../README.md#get-your-first-verdict) · [OpenR1 dataset and schema](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/blob/e4e141ec9dea9f8326f4d347be56105859b2bd68/README.md)

~~~sh
python -m pip install "pyarrow>=20"
python -m verimath.openr1 shard0.parquet --limit 1024 -o answers.jsonl
python -m verimath batch --review answers.jsonl > verdicts.jsonl 2> review.json
python -m verimath explain --line 22 answers.jsonl
~~~

With the pinned first shard, line 22 asks for the imaginary part of a complex number. Its key is `\text{D}`, the question declares the available letters, and the model ends its response with a boxed D. The last command prints `[equivalent] same option label`. On another shard, use an example line from your own review report. For an unrestricted import omit `--limit`. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Batch output and exit codes](cli.md#review-a-batch)

## Match a numeric key to an option

On the 0.4 development branch, use `records(path, map_choice_values=True)` or the following command for an opt-in evaluation.

~~~sh
python -m verimath.openr1 shard.parquet --all-generations --map-choice-values -o mapped.jsonl
python -m verimath batch --review mapped.jsonl
~~~

For example, with options `(A) 1`, `(B) 0.5`, `(C) 3`, `(D) 4` on separate lines and key `1/2`, a final `\boxed{B}` can match and `\boxed{D}` can be rejected. A numeric submission still uses the numeric key. The importer derives the correct letter from the question and key once per source row, preserving the original association even if options are reordered.

The importer requires an MCQ with a single consistent A–D, A–E or A–F list. Values must be distinct exact integers, terminating decimals or simple fractions with a unique key match. It also accepts a single dollar-delimited list with bold parenthesized TeX labels separated by `\qquad`. Missing options, duplicate values, units, unsupported expressions and recognized rounding or multi-select instructions prevent mapping.

Only a single terminal boxed letter in a supported answer format can use this mapping. The choice verifier reads the full original completion. A mapped record has `rubric_source="choice_values"`, the numeric key in `original_expected`, the matching letter in `expected` and the alphabet in `choices`. Other records retain their usual rubric. The importer cannot reliably identify every ambiguous question or incorrect dataset key. Inspect mapped records before using them for rewards. Report this evaluation separately from the default OpenR1 replay. The option cannot be combined with `rubric_columns`.

## Coordinate and interval requests

For an experimental run, enable `infer_answer_type=True` in `records()` or pass `--infer-answer-type` when exporting a shard.

```sh
python -m verimath.openr1 shard.parquet --all-generations --infer-answer-type -o questions.jsonl
python -m verimath batch questions.jsonl
```

For math word problems, this option recognizes a small set of explicit final instructions such as “Find the coordinates of point P”, “Give your answer as an ordered pair” and “Write your answer in interval notation”. It checks the delimiters and entry count of the key for compatibility. The model response never selects the rubric. Recognized records carry `rubric_source="question"` and `answer_type="tuple"` or `answer_type="interval"` for every generation of that question.

An unrecognized request keeps the default behavior. A passing mention of a point, a range or an interval is insufficient. The importer skips recognized multipart, alternative and polar-coordinate requests. The English patterns cannot establish that every question or key is unambiguous. Inspect the inferred rubrics before using them for rewards and report any results separately from the default OpenR1 benchmark.

Prefer trusted metadata when available. The experimental option and `rubric_columns` are mutually exclusive.

## Author-supplied rubrics

For an enriched Parquet file, map grading settings to separate, trusted columns. For example, an author can set `shape` to `tuple` or `interval`, or set `symbols` to `x,y` for a polynomial equation. Leave unused fields null.

~~~python
from verimath.openr1 import records

rows = records("authored.parquet", generation=None,
               rubric_columns={"answer_type": "shape", "variables": "symbols"})
~~~

This option disables choice inference. It accepts `variable`, `variables`, `answer_type`, `assignments`, `choices`, `unit`, `require_unit` and `abs_tol`. Use text for settings except the Boolean unit requirement. Every row needs a valid rubric. Missing or conflicting metadata raises an error. The adapter keeps completion extraction and exports the settings, `rubric_source="author"`, `source_row` and `generation`. Preserve the source revision and column mapping with your evaluation. Only a dataset curator can establish whether a column really comes from the author.

Keep this evaluation separate from the pinned OpenR1 replay. The importer reads no extra columns by default. The existing [Datasets adapter](huggingface-datasets.md) supports the same mathematical settings.

## Select a generation

~~~python
from verimath.openr1 import records

for row in records("shard0.parquet", generation=1, limit=10):
    print(row["id"], row["expected"], row.get("choices"))
~~~

`generation` defaults to 0. Use `--generation 1` to export the second response for every row. Each record contains the original UUID, answer key and complete generation, plus the generation index and `completion: true`. Repeated UUIDs stay in order. A null UUID stays null in the export, and its verdict is identified by line number. A verdict's one-based line number identifies its source row within that export.

The importer sets `choices` when an MCQ declares a single, complete A–D, A–E or A–F list in a recognized marker style and the entire reference is one of those labels. It recognizes plain and parenthesized labels and common TeX wrappers. Numeric keys and ambiguous lists use the ordinary math grader. The option selection uses the question and key. Dataset correctness flags and the model response play no part in it.

The importer reads five Parquet columns in batches of 32 rows. Memory use depends on the lengths of the questions and generations in each batch. With `-o`, it replaces the destination only after all selected rows convert successfully. Without `-o`, it streams UTF-8 JSONL to stdout. A later error can leave a partial stream. Diagnostics identify missing columns, invalid fields and missing generations. Source row indices in importer errors start at zero. [PyArrow batch reader](https://arrow.apache.org/docs/python/generated/pyarrow.parquet.ParquetFile.html) · [Field results and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/openr1-import.md)

## Grade every response to a question

Use `--all-generations` with the stable importer when questions have different numbers of responses. In Python, use `records(path, generation=None)`. The limit counts source questions. A question with an empty list emits no records. An invalid list or a non-text response raises an error.

~~~sh
python -m verimath.openr1 shard0.parquet --all-generations --limit 15 -o all.jsonl
python -m verimath explain --line 29 all.jsonl
python -m verimath explain --line 30 all.jsonl
~~~


Each export row carries the original UUID and two zero-based positions, `source_row` and `generation`. Use the verdict’s one-based `line` to find that pair in the export, even when UUIDs repeat or are missing. On pinned shard 0, lines 29 and 30 come from source row 14. Both submissions have key `34`. The first needs review and the second matches. [Three-shard replay and timing](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/openr1-import.md#all-generations)
