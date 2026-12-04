# Explicit yes/no and true/false answers

The development build compares two explicit yes/no answers, or two explicit truth values. Each answer may use lowercase English or an initial capital, optionally within a TeX text span. A truth value and a yes/no response require different questions. Numeric encodings, compound propositions and proofs need a separate interpretation. A review result carries no credit. [34 labelled examples](../examples/binary-answers.jsonl) · [Recorded CLI session](../examples/binary-answers.cast)

In a completion the word must stand alone or follow a complete answer heading. Truth values may also follow “the given statement is.” A leading closed thought block may contain alternatives. Competing visible answers, qualified introductions, another box or trailing conditions keep the submission in review. This deliberately excludes many ordinary proofs containing words such as “if” or “for.”

## Development replay

The previous build decided 218,556 of 440,433 generations. The new build decided **218,565**, gaining nine matches across eight distinct development prompts. Every previously definitive result was preserved. Three previously unsupported keys became readable and exposed submissions of 66,017, 69,438 and 69,697 bytes. Each exceeded the existing 65,536-byte limit and remained undecided. The other 1,137 changed diagnostics also stayed in review. [Revision, counts and hashes](binary-answers-development.json)

A separate Python reader checked the original key and final submitted word for every new decision. For each changed response the native engine also had to accept its submitted word, reject the opposite within the same family and abstain both for a mixed-family key and an injected conflicting declaration. These checks establish the engine's agreement with the key. [Audit and reproduction program](binary_answers.py)

## Checks against the questions

| Normalized prompt hash prefix | Mathematical check |
|---|---|
| af66d23922ae0380 | 8 kg and 8,000 g are the same mass. Under equal gravity neither object is heavier. |
| aa755e171d29940c | Initially the left and right numbers are 0 and 1 modulo 7. Multiplication gives 0 and the sum of cubes gives 1. The target is 3 modulo 7, so it cannot occur. |
| 0ef67fc8151e96eb | At 9 o’clock the smaller angle between the hands is 90°. |
| 0d9331a9d5b60996 | The three masses add to 1,900 kg. They fit within a two-metric-ton load limit. Two generations share this question. |
| aa0c9b784dea05df | Four lots of 250 g equal 1,000 g. |
| bf669ed411bb34e2 | Distributivity gives 23×4 = 20×4 + 3×4 = 92. |
| 581cd95f79bb3dba | For positive whole numbers, the least four-digit number is 1,000 and the greatest three-digit number is 999. Extending the claim to signed integers would change its truth. |
| 2c12094083b05567 | The usual Euclidean theorem that the interior angles sum to two right angles uses the parallel postulate. The source question refers to the triangle angle-sum theorem without restating it. |

## Timing and reproduction

On 16 balanced direct API examples the development build got all 16 correct, with a median of 0.9 µs and p95 of 1.3 µs. The prior build abstained on all 16. Math-Verify 0.9.0 using the existing TeX harness got 11 correct and abstained on five. On 16 unchanged rational arithmetic controls, both VeriMath builds had a 2.3 µs median and 2.6 µs p95. These are local measurements from one warm-up and five timed sweeps with caching disabled in VeriMath. [Timings, throughput and memory](binary-answers-timing.json)

Install the preceding build from bf16ab4 and the candidate in separate environments. Use the same pinned data and research dependencies as the [development baseline](stable.md). With the candidate interpreter, run the following from the repository root.

```sh
python benchmarks/binary_answers.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/binary_answers.py DATA --previous-python OLD_PYTHON --timing --output timings.json
```
