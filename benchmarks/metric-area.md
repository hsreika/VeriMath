# Metric area on OpenR1 geometry answers

The RC45 area rubric graded **53 of 58** original model responses to questions that explicitly requested a metric area. The default grader decided 15. All 38 additional decisions compared the final submitted number and area unit against the question's key. Several questions depend on diagrams. Agreement with the key measures the comparison, and grading the underlying geometry requires its own evidence. [Pinned dataset and license](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/tree/e4e141ec9dea9f8326f4d347be56105859b2bd68) · [Row identifiers and results](metric-area-results.json)

| Rule on the same full responses | Equal to key | Different from key | Ungraded | Median ms per 58 |
| --- | ---: | ---: | ---: | ---: |
| Exact math without units | 13 | 2 | 43 | 0.842 |
| Area in the unit requested by the question | 45 | 8 | 5 | 0.999 |
| Area with a required submission label | 32 | 6 | 20 | 0.998 |

Requiring a written label withdrew 15 bare-number decisions, including two differences. All three modes used the RC45 native Python binding. The benchmark also checked every default verdict and diagnostic against an installed RC43 wheel. A separate default replay on all 33,770 first-generation records from the same three shards produced byte-identical RC43 and RC45 JSONL. [Verified input and output hashes](angle-units-results.json) · [Replay commands](parallel-jsonl.md)

## A single key misses a possible area

In question `f01f4378`, the cardboard box has positive integer dimensions and satisfies `xy = xz + 3` and `yz = xy + xz − 7`. The stored key is 22 cm². One model response ends in 22 and a second ends in 94. Both describe boxes allowed by the written equations.

From `x(y−z) = 3`, there are two cases. For `x=1`, substitution gives `z²+z+4=0`, which has no real solution. For `x=3`, substitution gives `(z−1)(z−4)=0`. The dimensions `(3,2,1)` and `(3,5,4)` have surface areas 22 and 94 cm² respectively. The supplied solution discards the second box and takes the minimum. The written question gives no minimization instruction. A figure or an additional ordering requirement could resolve the choice. We would withhold a single-key training reward for this wording. [Selected responses](metric-area-results.json)

Another question, `6ebd0f3c`, supplies an explicit formula and asks for five decimal places. Substituting its given numbers in `0.024265 × 180^0.3964 × 70^0.5378` gives approximately 1.86751475838. The submitted 1.86751 m² satisfies the requested precision and 1.86744 m² falls outside it. The grader compares the supplied areas. This independent calculation checks the key for that question.

## Selection and timing

We scanned the original questions in all/train shards 0, 1 and 19 for an explicit request such as “in square centimeters,” “how many square meters” or a blank followed by the unit. We retained a single matching request and an unsigned decimal key, then graded every available generation. The 28 physical rows contain 25 distinct question IDs. Repeated IDs remain in the counts. Neither the submitted answer nor its agreement with the key was used to select questions. These results describe this selection.

For every decided response, a separate terminal-box reader read the decimal and optional unit from the original text and compared exact fractions using squared length scales. Another 112 constructed submissions exercised equivalent conversions, perturbed values, length labels and missing labels. Timings cover one warmed single-worker pass through all 58 complete responses using reusable verifiers, with 11 measured trials in rotating order on a Windows 11 Ryzen 7 7840HS. Disk access and dataset decoding happen before timing. [Raw timings](metric-area-results.json) · [Benchmark source](metric_area.py) · [Terminal recording](../examples/metric-area.cast)

To reproduce, install the current source, install PyArrow, and supply the three pinned Parquet files in the order shown. The baseline interpreter needs the RC43 wheel.

~~~sh
python benchmarks/metric_area.py shard-0.parquet shard-1.parquet shard-19.parquet --baseline-python /path/to/rc43/python --output area-results.json
~~~
