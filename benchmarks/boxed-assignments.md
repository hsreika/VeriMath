# Several boxed values with explicit variable names

Among the 440,433 development generations, 881 have a key listing two to eight distinct lowercase names assigned rational values. All 881 abstained under the original protocol. An independent reader looked for each name immediately before or inside a box in the complete visible response. It used exact fractions and required each name to occur exactly once among the recognized fields. [Counts, hashes and source locators](boxed-assignment-screen.json) · [Screening code](boxed_assignment_screen.py)

| Visible response | Generations |
|---|---:|
| Every box has a name and every value agrees with the key | 217 |
| Every box has a name and a value differs | 1 |
| Named values agree and additional boxes are present | 63 |
| A named value differs and additional boxes are present | 2 |
| Fields missing, repeated or outside the key | 424 |
| Fewer than two visible boxes | 167 |
| Unfinished reasoning block | 7 |

These are candidate formats. The screen does not decide whether a box is an intermediate step, whether the key includes every requested part or whether another assignment solves the original problem. The milestone counts zero new decisions from this experiment. Two regression cases also exercise the multipart examples with an explicitly declared assignment rubric. [Shared fixtures](../examples/assignments.jsonl)

## Source checks

- **A unique assignment.** Prompt `60cd9f47a15e` asks when $2^{px+q}=p\,2^x+q$ holds for all real x. For p ≠ 0, differentiating and dividing by p ln 2 gives $2^{px+q}=2^x$. Thus p = 1 and q = 0, which satisfies the equation. At p = 0 the equation would require $2^q=q$. For q ≤ 1 the exponential exceeds q, and for q ≥ 1 its tangent at 1 already exceeds q. The two named boxes give the complete solution.
- **A key that covers only the last part.** Prompt `a7c3a3138fdb` includes three continued-fraction questions. Part (a) gives 43/30. Part (b) gives 355/113 = 3+1/(7+1/16). In part (c), y = 8+1/y has positive solution 4+√17. The named boxes p = 4 and q = 17 agree with the entire key, which contains only part (c). Six of the 217 responses with matching named boxes have paired part markers in the question under the published screen. Other multipart questions can use different wording.
- **A valid swapped assignment.** Prompt `502ff1d8d3e1` asks for cos A and the two side lengths b and c. Since B+C = π−A, the given equation gives cos A = 1/3. The area gives bc = 6 and the cosine rule gives b²+c² = 13. Consequently b+c = 5, with possible ordered assignments (2,3) and (3,2). The submission boxes the cosine and one admissible order and also states the alternative in its working. Treating the three boxes as a two-field record would lose a requested answer and reject valid lengths.

To reproduce, run `python benchmarks/boxed_assignment_screen.py DATA --output report.json` with development commit `8d16191` as the installed engine and the pinned Parquet files. The driver verifies the shard digests and applies the frozen prompt split before inspecting responses. [Dataset manifest](openr1-v010-shards.json) · [Milestone](v0.2.0.md)
