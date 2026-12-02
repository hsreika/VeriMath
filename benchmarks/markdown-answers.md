# Markdown answer declarations

RC14 and RC27 awarded full credit to a response that said `**Answer:** B` and then `Final answer: A` when the key was A. The same error affected numeric answers and the TRL reward callback. RC28 recognizes the first declaration and abstains. A single heading such as `**Answer:** $\boxed{A}$` can now be graded directly. All 57 labelled completion-policy controls passed. RC27 disagreed on five, including the conflicting choice. [Fixtures](../fixtures/completions.json) · [Raw results](markdown-answers-results.json) · [Terminal transcript](../examples/markdown-answers.cast) · [Watch the recording](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.28/verimath-rc28-markdown-answers.mp4)

## Complete model responses

We compared the installed RC27 and RC28 wheel CLIs on 33,770 original first-generation OpenR1 responses. The inputs and baseline verdict files for all three shards matched the hashes from the RC27 import evaluation. Generation text, questions and choice settings were identical in both runs. [Dataset preparation](openr1-import.md)

| Shard | Rows | New decisions | Previous matches now ungraded | New differences from the key |
| --- | ---: | ---: | ---: | ---: |
| 0 | 11,257 | 44 | 8 | 0 |
| 1 | 11,257 | 48 | 5 | 2 |
| 19 | 11,256 | 38 | 1 | 1 |

A separate reader extracted the submitted label or exact scalar from each newly decided response. It compared option identity or an exact fraction, including rational multiples of π. All **127 matches and three differences** agreed. Fourteen previous matches now abstain. Five repeated a choice in a prose declaration followed by a separate box. Nine put prose between the heading and the box on the same line. The stricter policy costs coverage on these examples. The field sample supplies evidence about extraction coverage. The confirmed false credit came from the controlled conflicting-answer example. [All withdrawals and source lines](markdown-answers-results.json)

One new difference can be settled directly from the question. On shard 1 line 8882 the key gives six colors for the edges of a cube and the response submits seven. Seven colors on twelve edges force at least one color onto a single edge. That edge meets only four other edges, so it cannot meet all six other colors. Six colors suffice. Number vertices 0–7 in binary, joining vertices that differ in one bit. The six color classes can be the edge pairs `01/23`, `02/13`, `04/57`, `15/67`, `26/45` and `37/46`. Every pair of classes shares a vertex. The other two differences are comparisons with dataset option labels.

## CLI timing

The first 1,024 rows of each shard formed the 3,072-row timing sample. On Windows 11 x64, AMD Ryzen 7 7840HS, CPython 3.12.16 and a Rust 1.100.1 release build, RC27 took **283.03 ms median** (426.38 ms p95) and RC28 took **275.91 ms median** (406.28 ms p95). Each measurement starts a fresh wheel CLI process, reads the original JSONL, grades it and writes the verdict file. The driver alternates run order after one warm-up per version, records 11 times per version and checks the output hash after each measurement. The nearest-rank p95 is the largest of these 11 times. The observed median difference is small relative to the spread.

Install RC28 with PyArrow in the driver environment and RC27 in another environment. Use Python 3.11+ to run the driver and the three pinned Parquet shards from the importer evaluation. [Driver](markdown_answers.py) · [Shard 0 and 1 downloads](openr1-import.md#reproduce) · [Shard 19 download](openr1-import.md#held-out-shard) · [RC27 wheels](https://github.com/hsreika/VeriMath/actions/runs/46879176800)

~~~sh
python benchmarks/markdown_answers.py shard0.parquet shard1.parquet shard19.parquet --baseline-python PATH_TO_RC27_PYTHON --output local-markdown.json
~~~
