# Grading polynomial coefficients as written

A student can write `2x^2+4` or `.5n` using the variable declared by the question. RC23 grades those expressions directly. RC22 required an explicit multiplication sign. On 30 selected OpenR1 submissions, RC23 found **28 matches and two differences** against the supplied keys. Independent collection of rational coefficients agreed with all 30 decisions. [Python usage](../docs/python.md#declaring-the-problems-variable) · [Per-row labels and timings](literal-coefficients-results.json) · [Terminal recording](../examples/literal-coefficients.cast)

## What the two differences mean

- **Reflecting a graph.** The model submitted `2-x`. The key gives `3x-2`. Reflecting a point `(u,u)` on the line `y=x` across the vertical line `x=1` sends it to `(2-u,u)`. The reflected graph is therefore `y=2-x`. VeriMath correctly distinguished two polynomials, and the model answered the geometry question correctly. This row needs an answer-key correction before the verdict can be used as a training reward.
- **A two-colour problem.** The key gives `n^2+n-1` and the model gives `4n-3`. For `n=3` these predict 11 and 9. Enumerating all red/green colourings of the integers 1 through 10 finds two that avoid a monochromatic triple of summands and its sum. At 11, all 2,048 colourings contain one. Summands may repeat. This establishes the minimum of 11 for this instance and refutes the submitted general formula. [Enumeration and field selector](literal_coefficients.py)

## Sample and controls

The selector scans the first two pinned OpenR1 `all/train` shards in physical order. It retains the first qualifying generation per distinct whitespace-normalized question. The key must name a single variable. The letters e, i and j are excluded to avoid interpreting exponential or complex notation as real indeterminates. Both the key and the single terminal box must be flat sums of short rational-decimal monomials, with a compact coefficient on at least one side. The independent reader groups signed coefficients by exponent using Python’s `Fraction`. VeriMath receives each original answer key and the entire, unedited completion. The report includes source coordinates, completion hashes and every label.

For each response the driver also sets the key to the submitted polynomial plus one. RC23 rejected all 30 of these controlled differences. On a separate replay of 2,048 existing completions, one former abstention became a correct match on `4x-1`. One diagnostic moved from the key `6x-9` to the submission `y=6x-9`, which introduces an undeclared second variable. The other 2,046 rows were byte-identical. All 1,000 rows in the earlier rational workload were byte-identical. [Mixed replay](diagnostics.md) · [Rational workload](absolute-tolerance.md)

## Timings

Median elapsed time for all 30 original completions on Windows 11 x64, Ryzen 7 7840HS and CPython 3.12.16. Each method uses a release wheel, one verifier per declared variable, one worker, one warm-up and 15 measured passes through the Python API.

| Version and notation | Matches / differences / ungraded | Median per 30 |
| --- | --- | ---: |
| RC22, original text | 0 / 0 / 30 | 0.077 ms |
| RC22, explicit multiplication inserted in key and terminal box | 28 / 2 / 0 | 0.695 ms |
| RC23, original text | 28 / 2 / 0 | 0.792 ms |
| RC23, same explicit spelling | 28 / 2 / 0 | 0.800 ms |

RC22's shortest time reflects abstention on all inputs. These timings exclude dataset selection and the construction of explicit spellings. They measure this selected sample on one host.

## Reproduce

Install an RC23 release-mode wheel or the current checkout with Python 3.12. Keep RC22 in a separate environment for comparison. Download the two pinned shards, then run the command below. The driver verifies both input hashes. [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install pyarrow==26.0.1
python benchmarks/literal_coefficients.py shard0.parquet shard1.parquet --baseline-python /path/to/rc22/python --output results.json
~~~
