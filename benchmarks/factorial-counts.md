# Grading factorial answers

Eight reviewed counting questions contain factorials in their original OpenR1 answer keys. RC57 left all 16 submissions ungraded. With the same keys and complete submissions, the RC58 count rule accepted 14 and rejected two. This is a selected sample of factorial questions from shards 0, 1 and 19. [Pinned dataset](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68/all) · [Per-response results](factorial-counts-results.json)

| Shard / row (one-based row) | Independent count |
| --- | --- |
| 0 / 3478 | A team of eight can be paired with the opposing team in 8! ways. Each pair has two choices of colour, giving 8! × 2⁸. |
| 0 / 5962 | Every column needs one odd and one even number. Permute each group of seven, then choose which entry is on top in each column. The count is (7!)² × 2⁷. |
| 1 / 1044 | Fix the song and dance orders. Reserve two songs in each of the three interior gaps between dances, then distribute four songs across five gaps. There are C(8,4) = 70 distributions. The first submission used five and the second used 70. |
| 1 / 3391 | The maximum total displacement is twice the sum of the largest 15 positions minus twice the sum of the smallest 15, or 450. Equality requires swapping the two halves. Either half can be permuted independently, giving (15!)². |
| 19 / 28 | Enumerating all 5,040 permutations of the seven digits gives 720 numbers with remainder five modulo seven. |
| 19 / 1505 | Order six boys, choose one of their five interior gaps, then order four girls in that gap. There are 6! × 5 × 4! = 86,400 arrangements. |
| 19 / 2833 | Order the three families and the three people within each family. There are (3!)⁴ = 1,296 orders. |
| 19 / 3739 | Choose the pair of passengers and then the group of three. Assign each of the three groups to a distinct floor. C(9,2) × C(7,3) × 10 × 9 × 8 = 907,200. The first submission gave 1,260,000. |

RC57 also awarded credit for 2 on the constructed submission `5!\boxed{2}` in completion mode. The box marks a factor of a larger expression. RC58 sends it to review. Under the original rules for 68,505 complete OpenR1 responses, every verdict and diagnostic reproduced the earlier output hashes. Those original rubrics did not request count grading. [CLI recording](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/factorial-counts.mp4) · [Terminal transcript](../examples/factorial-counts.cast)

## Timing and reproduction

We compared the 16 extracted key/answer pairs and 16 off-by-one controls. Both graders agreed with all 32 labels. The median trial mean was **5.74 µs per pair** for VeriMath and **10.43 ms per pair** for SymPy’s strict ANTLR LaTeX parser followed by exact evaluation. The full-response checks above include extraction. These timings cover the extracted formulas with reference caching disabled in VeriMath. They exclude startup, file I/O and extraction.

The measurements used Windows 11 x64, a Ryzen 7 7840HS, CPython 3.12.16, Rust 1.100.1 in release mode, SymPy 1.14.0 and ANTLR 4.11.1. After one warm-up, the benchmark alternated the order of the two methods across eleven trials, repeating the faster method 100 times per trial. The report contains every trial and the dataset hashes. [Driver](factorial_counts.py) · [Shared timing method](binomial_counts.py)

Install the candidate wheel in one environment and RC57 in another. Supply the three pinned all/train Parquet shards. The optional exports reproduce the 68,505-response comparison. [Export instructions](openr1-import.md#all-generations)

~~~sh
python -m pip install pyarrow==20.0.0 sympy==1.14.0 antlr4-python3-runtime==4.11.1
python benchmarks/factorial_counts.py shard-0.parquet shard-1.parquet shard-19.parquet --baseline-python /path/to/rc57/python --exports all-0.jsonl all-1.jsonl all-19.jsonl --output factorial-results.json
~~~
