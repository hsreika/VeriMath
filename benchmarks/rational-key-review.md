# When a rational answer disagrees with the key

We reviewed **all 26 numerical disagreements** from the earlier 500-question OpenR1 sample. The questions and full responses supported eight correct final answers and seven incorrect ones. Eleven questions need more information or an explicit grading rule. This selection contains only numerical disagreements, so its counts cannot estimate the error rate across OpenR1. [Original selection](absolute-tolerance.md) · [Pinned dataset and license](https://huggingface.co/datasets/open-r1/OpenR1-Math-220k/blob/e4e141ec9dea9f8326f4d347be56105859b2bd68/README.md)

| Applied to the same 15 labelled responses | Correct answers accepted | Correct answers rejected | Incorrect answers rejected |
| --- | ---: | ---: | ---: |
| Original key, exact equality | 0 | 8 | 7 |
| Original key, absolute tolerance 0.01 | 3 | 5 | 7 |

A training system that rewarded exact agreement with the supplied key would penalize eight correct final answers here. Three separate **constructed** responses illustrate the opposite error. Each simply repeats a defective key and earns full credit. You can reproduce these three false accepts without downloading OpenR1. [Key-echo example](../examples/openr1-key-echoes.jsonl) · [Terminal recording](../examples/rational-key-review.cast)

## Eleven decisions replayed on the original responses

The identifiers are UUID prefixes. The results provide the full UUID, shard, physical row, generation, values and verdicts. The replay grades the final answer in the entire original response. A positive label concerns that final answer only. [Machine-readable results](rational-key-review-results.json) · [Executable calculations](rational_key_review.py)

| Question | Independent calculation | Submitted answer |
| --- | --- | --- |
| Running averages · `17d64d1e` | A jump at index j has total weight 1 − j/2001 in the variation bound for the running averages. Concentrating all 2001 units of variation at the first jump attains 2000. | 2001/2 is wrong. |
| Four-vertex graph · `fcf3ddd8` | The probabilities for A to lie in a component of size 1, 2 or 3 excluding B are 1/8, 1/16 and 1/16. Connection probability is 3/4. | 25/32 is wrong. |
| Numbered arithmetic exercise · `16055a8b` | The first fraction is 1 and the remaining term is 2. The leading “1.026.” is the exercise number. | 3.026 is wrong. |
| Pairwise averaging · `353e9935` | With j positive entries, each positive value is at least 2 raised to 1−j. Averaging two positives preserves the bound. Averaging with zero halves a value and increases j. Pairing the original slot with nine successive zeros attains 1/512. | 1/10 is wrong. |
| Trapezoidal integration · `7abe1771` | The integral is ln(2). A positive series with a geometric remainder places it between 0.693147 and 0.693148. Both bounds put 0.70 within the requested 0.01. | 0.70 is correct. |
| Three carp containers · `79bbf173` | The prompt weights removal-container sequences equally. Count the 57-step words for each feasible final triple and divide the count for (1,1,1) by the total. This gives 200/1853, or 0.108 to three places. | 0.014 is wrong. |
| Drawing balls · `d69b0ebd` | Twelve of 30 ordered distinct draws have product divisible by four. Exactly three of four participants win with probability 4 × (2/5)³ × (3/5) = 96/625. | The submitted fraction differs. |
| Larger negative cubic root · `c1b4060e` | The cubic decreases on (−1,0) and changes sign between −0.694595 and −0.694585. The requested five-place answer is −0.69459. | −0.69459 is correct. The key has six decimal places. |
| Face incenters · `8f501cc4` | The centered tetrahedron has squared coordinate magnitudes 11, 5 and 5/4. The face incenters' barycentric determinant scales the volume by 3/100. The new volume squared is 11/25, giving 0.66 to the nearest hundredth. | 0.42 is wrong. |
| Mixed-number arithmetic · `b93e4dd0` | The printed expression gives 8 − (119/50 − 8/9) + 1/10 = 1487/225. The key is 6.62. | 1487/225 is correct. |
| Distinct lottery tickets · `4631ace0` | The probability is 100 divided by the number of ways to choose six numbers from 45, exactly 5/407253. | The exact probability is sufficient. The request for an estimate supplies no rejection threshold for nearby values. |

## Four correct answers that depend on context

These receive positive labels after reading the full response. The replay leaves their bare final numbers for a reader. Substituting a new bare key could reward a future answer in the wrong unit.

| Question | What the response supplies |
| --- | --- |
| Test-tube dilution · `dcaba999` | It explicitly reports the fraction removed each time. One quarter of the stated 200 mL is 50 mL. The final concentration ratio is (3/4)⁴ ÷ (3/4)² = 9/16. |
| Crossing out numbers · `a33dbd36` | It says to remove two copies of 1.01. In cents, 111a + 101b = 2019 has just one feasible remaining pair, (10,9). The key repeats the target sum. The boxed count omits which numbers to remove. |
| Falling particles · `436891d1` | With fall distance H and head start h, the separation is 2√(Hh) − h. This rounds to 34,600 µm, or 34.6 mm. The response identifies micrometres immediately before its box. Its intermediate conversion to centimetres is erroneous. |
| Two drains · `b6b58e12` | The rates add to 4/3 basins per hour. The response explicitly gives 3/4 hour. The stored 45 denotes minutes in the source solution. |

## Eleven questions withheld from binary scoring

| Question | Evidence or unresolved assumption |
| --- | --- |
| Partition game · `1069d785` | Under uniform pair selection and optimal play by B, minimizing over integer partitions gives the key, 241/1512. Other strategies for B define different experiments. |
| Batch of lamps · `276a5c3c` | The finite population mean is fixed. A normal sampling approximation can give an interval procedure. The observed sample moments alone do not specify an exact posterior probability for that mean. |
| Logarithm transcription · `d98a109a` | The printed operators and exponents are damaged. Reconstructing the expression changes its value. |
| Meteor streams · `ef89af98` | The encounter rates determine the sum and absolute difference of the two speeds divided by the spacing. The per-stream stationary period is 9.1 s if the meteors overtake the ship, or 91/3 s if the ship overtakes them. The submitted 15.2 s is a rounded mean across both streams under the latter reading. Individual event spacing depends on phase. |
| Finite arctangent sums · `e4f38c8b` | The printed rational expression is approximately 3.1415926526163345. The two outputs are its correct roundings at eight and nine decimal places. The prompt specifies no precision. |
| Lucky ticket · `8f47417c` | Of one million uniformly sampled six-digit codes, 1,296 have both half-sums equal to seven and 55,252 have equal half-sums. The key gives the joint probability 1,296/1,000,000. The submission conditions on holding a lucky ticket, giving 1,296/55,252. |
| Averages diagram · `d52940c9` | The prompt refers to a figure. Its text does not identify which circles connect to which squares. |
| Inconsistent equations · `98547b9d` | Using the first identity at x=0 and the second at x=1 gives f(2)=2. Using the first at x=2 and the second at x=3 gives f(2)=3. No function satisfies both identities on the stated domain. |
| Gigaseconds to years · `537075ee` | The result depends on the year length and requested precision. The response gives about 95.13 using 365-day years and boxes approximately 95 whole years. |
| Telescoping product · `48fe3757` | The product is (c+1)/(2c), so d=57+57/c. Even requiring integer c and d permits d=76, 60 or 58. The stored 58/114 is the product for c=57. Every possible d exceeds 57. |
| Random calculator keys · `a31bc26c` | The text refers to a keypad diagram whose URL returned HTTP 404 during review. The random keypress and observation rules also need specification. |

The public RC33 wheel reproduced all 26 source-key verdicts, all 11 automated question-specific decisions and all three key-echo outcomes. The CLI commands below use the later `check-labels` command from the source build.

## Reproduce the audit

Use Python 3.11 or later in a checkout with VeriMath and PyArrow installed. We tested with PyArrow 26.0.1. Supply the original two Parquet shards. The driver checks both file digests and the identity and completion bytes for every case. It exports the 15 project-reviewed final-answer labels for the CLI. A separate file contains just the 26 original questions and UUIDs, so another reviewer can record assumptions before seeing either answer. Six questions had prior review notes. A second human annotation remains open. [Shards and revision](absolute-tolerance.md#reproduce)

~~~sh
python benchmarks/rational_key_review.py shard0.parquet shard1.parquet --labels reviewed.jsonl --questions questions.jsonl --output results.json
python -m verimath check-labels reviewed.jsonl
python -m verimath check-labels --abs-tol 0.01 reviewed.jsonl
python -m verimath check-labels examples/openr1-key-echoes.jsonl
~~~

Each CLI check above exits with status 1 because it finds a disagreement.

On Windows x64 with CPython 3.12.16 and native RC43, the original keys took a median **0.226 ms** per sweep of the 11 automated cases. The question-derived rules took **0.239 ms**. After preparing the keys and warming each method once, 21 timed sweeps alternated method order. Each sweep grades the full responses and checks the decisions. The ln(2) case checks both certified endpoints. Dataset loading and mathematical review are outside the timing. [Per-sweep measurements](rational-key-review-results.json)
