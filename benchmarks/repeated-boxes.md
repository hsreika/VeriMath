# When several boxed answers agree with one key

The ordinary grader flagged 27,596 development responses with multiple visible boxes. In **882 responses across 591 distinct prompts**, every separately parsed box matched the one stored key under the original choice or math configuration. The screen only considers two through eight disjoint, balanced boxes. Removing the surrounding text can discard a second requested quantity, a qualification or an entire proof. These isolated matches do not add decisions to the release baseline. [Counts, fingerprints and example locators](repeated-box-screen.json) · [Screening code](repeated_box_screen.py)

| Source prompt | What equal boxes establish |
|---|---|
| `07797d7c99ab` asks for gcd(455, 299). | Both boxes contain 13. Euclid’s algorithm gives remainders 156, 143, 13 and 0. Repeating 13 here is consistent with the single requested answer. |
| `f4170f67bb26` asks for the arc length and area of a sector. | With radius 2 cm and angle 2 radians, the answers are 4 cm and 4 cm². Both boxes contain 4. They refer to different quantities. A scalar key of 4 cannot grade both units or detect swapped fields. |
| `8609e07bb103` asks for a rhombus side from the diagonal sum L and area S. | Both boxes select A, the stored key. If the diagonals are p and q, then p+q=L, pq=2S and the side squared is (p²+q²)/4 = (L²−4S)/4. Option A gives (L²−4S)/2 under the square root. It is incorrect. |

The examples were selected to illustrate three distinct outcomes. This screen does not estimate their frequencies. A caller grading a multipart task can provide named fields and individual keys when the source supplies them. Repeating a bare scalar is insufficient evidence to reinterpret the task automatically. [Structured assignment semantics](../docs/semantics.md) · [Milestone ledger](v0.2.0.md)

## Reproduction

Use development commit `0bd8039`, the pinned dataset and the original normalized-prompt split. The screen verifies all shard digests, counts the original multi-box diagnostic, then grades each isolated box in strict mode. The fingerprints use the shard, normalized prompt identifier, generation and box count. [Dataset and environment](stable.md)

~~~sh
python benchmarks/repeated_box_screen.py DATA --output repeated-box-screen.json
~~~
