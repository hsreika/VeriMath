# Grading speed on travel questions

The source build grades a single speed in the unit specified by the question. On five reviewed OpenR1 questions, the ten original answers all matched independently calculated speeds. Nine answers explicitly named the unit. When labels were required, those nine passed and the bare answer went to review. PyPI v0.1.0 does not accept a speed rubric. Under its default rule it graded the bare answer and abstained on the nine labelled ones. [Measurements and row IDs](metric-speeds-results.json) · [Recorded CLI examples](../examples/metric-speeds.cast)

## Independent references

We selected five non-multiple-choice questions from development shard zero that ask for one speed and supply enough information to calculate it. We solved them from the question text before checking the generations and used every generation from those rows. One prompt also prints its answer. The five questions test unit handling on final answers. They cannot estimate how often a model solves travel problems correctly.

| Row | Derivation in kilometres per hour |
| ---: | --- |
| 1149 | The two journeys cover equal distances at 60 and 90 km/h. The average is the harmonic mean, 2/(1/60 + 1/90) = **72**. The prompt also displays 72. |
| 2069 | The raft drifts (40 − 28)/3 = 4 km in one hour. For boat speed v > 4, 40/[3(v + 4)] + 28/[3(v − 4)] = 1. The positive solution is **68/3**. |
| 2592 | Write b for the bus and c for the cyclist. At the first meeting the two have covered 8 km in total in 1/6 hour, so b + c = 48. Before the next meeting the cyclist goes another 2/3 km and the bus covers 2(c/6) + 2/3 km. Equal elapsed time gives 2b = c² + 2c. Thus c = 8 and b = **40**. |
| 3449 | Equal uphill and downhill distances give 8(v − 3) = 4(v + 3), so the level-ground speed is **9**. |
| 8050 | For boat speed v > 2, the difference between the two journey times is 165/(v − 2) − 165/(v + 2) = 4 hours. Hence v² = 169 and v = **13**. |

Adding 1 km/h to each reference made all ten original responses fail the ordinary speed rubric. The unit tests also compare all 900 ordered pairs formed from six metric lengths and five time units against independently calculated rational factors. Each pair has an equal-speed and a different-speed control. [Unit and resource-limit tests](../tests/test_units.py)

## Timing and reproduction

On Windows 11 x64 (Ryzen 7 7840HS, CPython 3.12.16), the source build took a median **0.085 ms per ten responses** with the speed rubric and **0.087 ms** with a label required. The public default took 0.036 ms and the source default took 0.038 ms. The default rules returned early on nine responses. Each measurement times eleven groups of twenty sweeps after warm-up, with one worker and a reused verifier. Times include grading the full text and exclude input loading and process startup.

Build the source wheel in a Python 3.11+ environment with PyArrow. Install `verimath==0.1.0` from PyPI in a second environment. The comparison reads the pinned first shard, verifies its SHA-256 and records each native module's digest and timings. [Source file manifest](openr1-v010-shards.json) · [Benchmark program](openr1_speeds.py)

~~~sh
python benchmarks/openr1_speeds.py data/openr1/all/train-00000-of-00020.parquet --baseline-python /path/to/public/python --output speeds.json
~~~

A separate full replay under the default grading rules reproduced all 20 v0.1.0 shard fingerprints across **456,559 generations**. Each fingerprint includes the decision, diagnostic side, byte offset, message and witness. Shard 18 remained outside question selection. [Full replay method and reference fingerprints](stable.md#openr1-all-questions-and-generations)
