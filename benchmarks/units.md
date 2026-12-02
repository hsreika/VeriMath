# Grading answers with physical units

A question asks for a duration in minutes. Its reference is `90 \text{ minutes}`, and the model submits `\boxed{90}`. RC15 abstained on the reference. RC16 accepts the answer when the caller declares `unit="min"`. The same configuration accepts `1.5 h` and rejects `90 h`. If the question permits the student to choose any unit, the caller can require the student to label the submitted value. [Executable examples](../docs/python.md#grading-physical-quantities) · [Recorded CLI, tests and benchmark](../examples/units.cast)

## Field evaluation

We searched the first two pinned OpenR1 all/train shards for questions containing one occurrence of “how many” followed by one of twelve unit names. The selector required a rational key and a readable, terminal boxed rational from a model generation. It retained the first eligible generation per distinct question after whitespace normalization. We reviewed the unit requested in the 26 qualifying questions. Two additional questions had explicitly labelled minute keys. Together they cover minutes (10), kilometres (4), seconds (3), hours (3), days (3), metres (2), grams (2) and centimetres (1). Volume conversion is covered by the unit tests. The manifest identifies each retained row by shard, physical index and generation. Both verifiers received each original key and full completion. [Selection and scoring](units.py) · [Manifest, hashes and timings](units-results.json)

All 28 original submitted numbers matched their keys. To test the effect of labels, we replaced just the contents of each final box three ways. Pint with rational arithmetic supplied the scaled equivalent. A second variant used the original number with the alternative unit. A third used an incompatible dimension.

| Submitted answer | RC15 decisions | RC16 decisions | RC16 ungraded |
| --- | ---: | ---: | ---: |
| Original model response | 25 accepted | 27 accepted | 1 |
| Equivalent quantity in a different unit | 0 | 27 accepted | 1 |
| Same numeral in a different scale | 0 | 27 rejected | 1 |
| Wrong physical dimension | 0 | 27 rejected | 1 |

Every decision agreed with the independent labels. The four RC16 abstentions came from the same completion and its three variants. Its final bare box followed a separate display ending with `\]`. The completion extractor treated the box as a possible operand. The 84 substitutions are constructed controls. The sample measures coverage of these forms and gives no estimate of how often models naturally submit the wrong unit.

A separate basin problem illustrates the limit of a bare number. The key is 45 minutes. The model derives three quarters of an hour but boxes only `3/4`. With `unit="min", require_unit=True`, RC16 leaves the original response ungraded. Changing only the final box to `3/4 h` yields a match. The grader uses the submitted unit and the configured rubric. It does not read the reasoning to assign the box a unit. [Basin row and completion digest](units-results.json)

## Timing

Both implementations prepared their keys before the timer. In each sweep they parsed the same 84 short candidate strings, converted to the question’s unit and graded the result. Pint 0.26.2 used a shared unit registry with `Fraction` as its noninteger type. We checked all 84 labels after each sweep. After one warm-up we alternated execution order over 21 measured sweeps on Windows 11 x64, Ryzen 7 7840HS, CPython 3.12.16. [Pint quantities](https://pint.readthedocs.io/en/stable/getting/tutorial.html) · [Timing implementation](units.py)

| Implementation | Median per 84 candidates | 95th percentile |
| --- | ---: | ---: |
| VeriMath RC16 prepared references | 0.241 ms | 0.442 ms |
| Pint with exact fractions | 15.307 ms | 40.576 ms |

These timings cover the supported single-unit vocabulary. Full-completion extraction, process startup, registry construction and dataset I/O are outside the timed region. Pint supports a much wider range of unit expressions. The user-facing CLI comparison above measures verdicts on the full responses.

## Verification and reproduction

On Windows, the installed wheel passed 85 Python tests and 75 executable Python documentation examples. AddressSanitizer completed 50,000 fuzz inputs with seed 113. A one-step CPU GRPO run gave `3/4 h`, `45 kg` and an unlabelled `45` advantages of +0.5, −0.5 and 0 and changed model weights. RC15 and RC16 returned identical stdout, stderr and exit status on 2,048 previous model responses and another 1,000 exact and absolute-error rows. [Policy tests](../tests/test_units.py) · [Trainer example](../examples/trl_cpu_smoke.py) · [Terminal recording](../examples/units.cast)

Use Python 3.12 for the driver. Install this source checkout in one environment and the linked RC15 revision in another. Download the two pinned shards. The driver verifies the file hashes, reselects and grades the records and writes each timing sample to JSON. [RC15 source](https://github.com/hsreika/VeriMath/tree/ce15e513056e545ee5488d08f25ec8ce13327c83) · [First shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00000-of-00020.parquet) · [Second shard](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/resolve/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00001-of-00020.parquet)

~~~sh
python -m pip install . pyarrow==26.0.1 pint==0.26.2
python benchmarks/units.py shard0.parquet shard1.parquet --baseline-python PATH_TO_RC15_PYTHON --output local-results.json
~~~
