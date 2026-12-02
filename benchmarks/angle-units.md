# Grading degree and radian answers

A triangle question gives `a² + b² − c² = ab` and asks for angle C. The cosine rule gives `cos C = 1/2`, so the source key of 60° and the model’s π/3 radians describe the same angle. The model explains both units and then boxes just π/3. If a grader interprets bare values as degrees, that final box earns zero. A rubric requiring a unit sends it to review. A rubric specifying radians for bare answers accepts it. [Pinned input file, zero-based row 10522](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/blob/e4e141ec9dea9f8326f4d347be56105859b2bd68/all/train-00019-of-00020.parquet)

For a question allowing either unit, RC43 can require a label on the submission.

~~~sh
python -m verimath explain --unit deg --require-unit "60°" "(pi/3) rad"
~~~

The same verifier compares negative angles, angles larger than one turn and symbolic values containing π or square roots. A 420° rotation differs from 60° by one full turn. The optional absolute tolerance is in the declared unit. [Python API](../docs/python.md#grading-angles) · [Mathematical contract](../docs/semantics.md#physical-quantities)

## Replay on OpenR1

We selected every generation-zero record with a decimal reference and an explicit degree label from three pinned shards. This selected 144 of 33,770 responses. Each rubric saw the original reference and the entire original completion. The original default RC42 rubric returned unsupported on all 144 reference keys. [Pinned dataset and license](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68) · [Input hashes, verdict counts and timing samples](angle-units-results.json)

| Interpretation of the final answer | Matches | Differences | Sent to review | Median per 144 | p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Require a unit on the submitted angle | 81 | 2 | 61 | 2.639 ms | 2.812 ms |
| Treat bare values as degrees | 121 | 6 | 17 | 2.630 ms | 2.656 ms |
| Treat bare values as radians | 85 | 42 | 17 | 2.839 ms | 2.901 ms |

The two explicitly labelled differences submitted 30° against 22°, and 45° against 135°. Of the 44 additional decisions enabled by allowing bare values, 40 were bare numbers equal to the degree key. The other four were bare fractions of π equal to the key in radians. Selecting a convention from the magnitude of the submitted number would let the response choose its own grading rule. Use the convention in the question, or require labels when the question leaves the unit open.

An independent reader checked each decided final box using rational coefficients and an integer power of π. This checked the submitted value against the source key under each convention. The remaining 61 cases under the label requirement include unlabelled, ambiguous and unparsed responses. These selected geometry questions measure coverage on degree-labelled keys.

For each source key the benchmark also submitted three explicitly labelled radian controls. One represented the same angle, one differed by one degree and one differed by a full turn. All 432 verdicts agreed with exact rational arithmetic on the coefficients of π. A separate comparison using the existing default command reproduced the complete ordered output and summary from RC42 on all 33,770 responses.

## Reproduce

Use generation-zero JSONL exports of shards 0, 1 and 19 in that order. The driver checks the hashes, runs both installed CLI versions, and times the new rubrics in the candidate environment. Each timed call to `verify_batch` uses one worker and includes the Python boundary, native extraction, verification and construction of 144 verdicts. File reading and the independent checks are outside the timer. After one warm-up per rubric, eleven measured sweeps rotate the order. The nearest-rank p95 is the largest of eleven measurements. The recorded host ran Windows 11 x64 on a Ryzen 7 7840HS, CPython 3.12.16, Rust 1.100.1 and a release build. [Export instructions](parallel-jsonl.md#reproduce) · [Benchmark driver](angle_units.py) · [Recorded CLI, tests and replay](../examples/angle-units.cast)

~~~sh
python benchmarks/angle_units.py shard0.jsonl shard1.jsonl shard19.jsonl --baseline-python path/to/rc42/python --output results.json
~~~
