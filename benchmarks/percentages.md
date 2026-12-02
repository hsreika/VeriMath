# Grading percentage answers

“What percent?” and “what probability?” can have the same mathematical answer and require different readings of a bare number. In one OpenR1 question, 350 of the first 1,000 positive integers are divisible by exactly one of 4 and 5. The boxed answer `35` matches the key `35\%` under a percent rubric. In a chess question, the probability of a draw is 80% minus 60%. The boxed answer `0.2` matches `20\%` under a ratio rubric. RC22 handles both using the question's declared scale. [Usage](../docs/python.md#grading-percentages-and-ratios)

## Original responses

We scanned generation zero for all 22,514 rows in the first two pinned OpenR1 `all/train` shards. The selector requires a decimal key, one final boxed decimal after any leading reasoning block, and an explicit percent sign on at least one side. It admits the sign inside the box or immediately after the box or math span. Of the 29 selected rows, four were withheld during review because the question requested multiple values, required a direction, or left the bare key's scale unclear. Selection uses no verifier output or upstream judge flag. The driver preserves the reference and entire original model response. [Reviewed rows, hashes and exclusions](percentages-results.json) · [Dataset revision](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68)

| Grading policy | Matches | Differences | Ungraded |
| --- | ---: | ---: | ---: |
| Default math, RC21 and RC22 | 0 | 0 | 25 |
| RC22, question-declared percent or ratio | 22 | 2 | 1 |
| RC22, 50 constructed factor-of-100 errors | 0 | 48 | 2 |

Every decision agreed with an independent rational comparison to the key. Each control changed only the final numeral by multiplying or dividing it by 100. All three abstentions involved a budget exercise whose final box followed the Markdown expression `**25%**`. The extractor treats the preceding asterisk as a possible multiplication operator. The sample describes coverage for this selected answer form. It gives no population estimate of model accuracy. [Selection, controls and oracle](percentages.py)

We replayed the 25 responses through the optional Inspect AI scorer in two tasks. The percent task logged 17 correct, two incorrect and one unscored response. All five responses in the ratio task received credit. Every per-sample status matched the direct API. [Inspect integration](../docs/inspect.md)

The wine-barrel submission gives 81.9% and its key gives 81.846%. With uniform mixing, replacing one litre out of 250 each day for 50 days leaves exactly `100 × (249/250)^50` percent, about **81.840245%**. Both printed values differ from this calculation. In the sector problem, the submission gives 51% and the key gives 64%. The model places two square vertices on the circular arc. The conventional placement with a square corner at the sector center gives `200/3.14` percent, which rounds to 64%. The recorded verdict concerns the two numeric answers. Judging the geometry requires a separate review of the square placement.

## Scalar timing

Each sweep grades 75 short pairs derived from the 25 originals and their controls. Both implementations parse the submitted decimal and its optional percent suffix on every call. The Python reference uses a compiled pattern, `fractions.Fraction` and exact integer scale factors. The cached variants reuse parsed keys within their respective implementations. Both produce the same 75 ordered decisions in each round.

| Per 75 comparisons | Median | p95 |
| --- | ---: | ---: |
| VeriMath, reference cache enabled | 145.3 µs | 224.6 µs |
| Python Fraction, reference cache enabled | 352.1 µs | 737.3 µs |
| VeriMath, reference cache disabled | 210.5 µs | 280.6 µs |
| Python Fraction, reference cache disabled | 562.4 µs | 729.3 µs |

Measurements used a Windows 11 x64 Ryzen 7 7840HS, CPython 3.12.16 and an optimized Rust build. One warm-up preceded 21 timed rounds with a rotating execution order. The p95 is the twentieth ordered observation. Field selection, correctness checks and reading model reasoning are outside these short-answer timings. An additional replay compared both CLIs on the earlier 2,048 mixed and 1,000 rational rows. Statuses, diagnostics, output bytes and process exit codes agreed. [Raw timings](percentages-results.json) · [Terminal recording](../examples/percentages.cast)

## Reproduce

From an RC22 checkout, install the benchmark dependencies, supply the two pinned shards in order and point the driver at a Python installation of the RC21 wheel. Python 3.11 or later is needed for the benchmark driver. Its input hashes identify the exact files.

~~~sh
python -m pip install . pyarrow==26.0.1
python benchmarks/percentages.py train-00000-of-00020.parquet train-00001-of-00020.parquet --baseline-python /path/to/rc21/python --output percentages-local.json
~~~
