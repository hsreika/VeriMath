# Grade an OpenR1 Parquet shard

Use the optional OpenR1 importer on a local `OpenR1-Math-220k` Parquet shard. It exports one JSONL record per source row. The Python API and CLI use the same conversion. Install from an RC27 source checkout with Rust and a native linker, or install a built RC27 wheel and add `pyarrow>=20` to its Python environment. [Build options](../README.md#choose-a-build) · [OpenR1 dataset and schema](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/blob/e4e141ec9dea9f8326f4d347be56105859b2bd68/README.md)

~~~sh
python -m pip install ".[openr1]"
python -m verimath.openr1 shard0.parquet --limit 1024 -o answers.jsonl
python -m verimath batch --review answers.jsonl > verdicts.jsonl 2> review.json
python -m verimath explain --line 22 answers.jsonl
~~~

With the pinned first shard, line 22 asks for the imaginary part of a complex number. Its key is `\text{D}`, the question declares the available letters, and the model ends its response with a boxed D. The last command prints `[equivalent] same option label`. On another shard, use an example line from your own review report. For an unrestricted import omit `--limit`. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Batch output and exit codes](cli.md#review-a-batch)

## Select a generation

~~~python
from verimath.openr1 import records

for row in records("shard0.parquet", generation=1, limit=10):
    print(row["id"], row["expected"], row.get("choices"))
~~~

`generation` defaults to 0. Use `--generation 1` to export the second response for every row. Each record contains the original UUID, answer key and complete generation, plus the generation index and `completion: true`. Repeated UUIDs stay in order. A null UUID stays null in the export, and its verdict is identified by line number. A verdict's one-based line number identifies its source row within that export.

The importer sets `choices` when an MCQ declares a single, complete A–D, A–E or A–F list in a recognized marker style and the entire reference is one of those labels. It recognizes plain and parenthesized labels and common TeX wrappers. Numeric keys and ambiguous lists use the ordinary math grader. The option selection uses the question and key. Dataset correctness flags and the model response play no part in it.

The importer reads five Parquet columns in batches of 32 rows. Memory use depends on the lengths of the questions and generations in each batch. With `-o`, it replaces the destination only after all selected rows convert successfully. Without `-o`, it streams UTF-8 JSONL to stdout. A later error can leave a partial stream. Diagnostics identify missing columns, invalid fields and missing generations. Source row indices in importer errors start at zero. [PyArrow batch reader](https://arrow.apache.org/docs/python/generated/pyarrow.parquet.ParquetFile.html) · [Field results and recording](../benchmarks/openr1-import.md)
