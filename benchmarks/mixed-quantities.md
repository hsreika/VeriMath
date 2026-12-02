# Grading mixed numbers with units

A basement pump problem gives the key $1\frac{3}{4}$ and asks for elapsed time in hours. The three pumps remove $3/8$ of the water in the first half hour. The remaining two work at $1/2$ basement per hour, so the total time is $1/2 + (5/8)/(1/2) = 7/4$ hours. Both model responses give a boxed $7/4$ followed by “hours.” RC35 accepts the original responses and the equivalent `105 min` with `answer_type="mixed_number", unit="h"`. Callers can require a unit on the submission or specify an absolute tolerance in hours. [Python example](../docs/python.md#mixed-numbers-with-units-or-a-tolerance) · [14-second terminal recording](../examples/mixed-quantities.cast)

## Field results

The earlier mixed-number study selected 56 distinct questions from three pinned OpenR1-Math-220k shards. We kept every question containing “how many” followed by one of the unit names in the [selection expression](units.py), or “what percentage”, and added the motivating pump problem. That yields ten questions and twenty original model completions. Every completion matched its earlier recorded hash. The review records an independent fraction calculation for each key and a transcription of each submitted answer. [Selection and calculations](mixed_quantities.py) · [Earlier cohort](mixed-numbers.md) · [Pinned dataset](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68/all)

| Grading configuration | Correct numeric answers accepted | Abstentions | Median per 20 responses | p95 per 20 |
| --- | ---: | ---: | ---: | ---: |
| RC34, unit with original key | 0 | 20 | 0.0218 ms | 0.0223 ms |
| RC34, mixed numbers alone | 5 | 15 | 0.1629 ms | 0.3443 ms |
| RC34, unit with key preconverted to an improper fraction | 8 | 12 | 0.1752 ms | 0.2274 ms |
| RC35, mixed numbers and unit with original key | 11 | 9 | 0.2200 ms | 0.3121 ms |

Fourteen responses gave a correct numeric answer. Six gave a choice letter, which the numeric rubric leaves undecided. Of the three remaining numeric abstentions, two have explanatory prose after their boxed answers and one uses a Chinese unit and punctuation. All twenty submissions were graded in full. The field sample contained no incorrect numeric submissions, so it cannot estimate the rate of credit for wrong answers. [Per-response decisions and timing samples](mixed-quantities-results.json)

## Conversion controls

Each of the ten references supplies five controls, with the candidate's unit required. The grader accepted all ten quantities converted to a different unit and all ten original mixed numbers with the correct unit. It rejected all ten substitutions that changed the scale without converting the number and all ten changes of physical dimension. It abstained on all ten missing units. These fifty generated cases are reported separately from the original responses. The default grader also reproduced the previous verdicts and per-shard summaries across 33,770 OpenR1 completions. [Controls](mixed_quantities.py) · [Compatibility corpus and verdict hashes](answer-headings-results.json)

## Reproduce

Build the RC35 checkout with CPython 3.12. Use a second environment for the RC34 baseline at commit `9901540`. Download `all/train-00000-of-00020.parquet`, `all/train-00001-of-00020.parquet` and `all/train-00019-of-00020.parquet` from the pinned revision linked above. Pass the paths in that order. The driver checks the input hashes and package versions. [RC34 baseline](https://github.com/hsreika/VeriMath/tree/9901540137610095565e3984c2fd8e0023ea188c)

~~~sh
python -m pip install . pyarrow==26.0.1
python benchmarks/mixed_quantities.py shard0.parquet shard1.parquet shard19.parquet --baseline-python PATH_TO_RC34_PYTHON --output local-mixed-quantities.json
~~~

The recorded run used Windows 11 x64 (build 26200), an AMD Ryzen 7 7840HS, CPython 3.12.16 and a Rust 1.100.1 release build for RC35. Each configuration warmed up on the field and control sets, then graded all twenty responses 51 times. Median and p95 are the 26th and 49th ordered sweep times. The timed loop includes the Python calls and reading each decision. Shard I/O, verifier construction and key preconversion occurred outside the loop. The configurations decide different numbers of responses, so the timings describe the cost of each configuration on this sample. [Benchmark driver](mixed_quantities.py)
