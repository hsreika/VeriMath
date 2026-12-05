# Reading a choice after a calculation

On the v0.2 development branch, a declared choice question can end with `The sum is 4, which corresponds to option \boxed{B}.` The result introduces a separate, explicit selection. A box that simply names the value of a quantity still goes to review. The extractor requires a recognized quantity, a number or a single inline math span, and a complete selection clause. A competing visible option letter, another box or a qualified introduction can trigger review. Strict and final-line modes retain their own framing rules. [20 labeled cases](../examples/choice-conclusions.jsonl) · [Recorded CLI session](../examples/choice-conclusions.cast)

## Development coverage

The functions baseline included 28,681 development abstentions with the diagnostic “expected a single final choice on its own answer line.” On the pinned development partition, the preceding branch head graded 218,124 of 440,433 submissions. This change graded 218,313. All 189 changed verdicts went from review to a match. No prior decision changed. The grader used the reference, full completion and existing choice metadata. Shard 18 was filtered by the frozen prompt-hash split before Python materialized generations. No held-out verdicts were computed. [Transition counts and hashes](choice-conclusions-development.json) · [Replay](choice_conclusions.py)

For every change, a separate reader decoded the reference label and single final box. All 189 comparisons agreed. For each submission, the new grader accepted its submitted label as the key, rejected a different in-alphabet key and abstained after an injected competing declaration. This validates the extracted choice against the key. It does not establish that all dataset keys or model derivations are correct.

### Source-question checks

The following checks use the first four distinct changed development prompts in dataset order. Their identifiers are prefixes of the normalized prompt hashes produced by the replay.

| Prompt | Choice | Independent mathematical check |
|---|---|---|
| `6839014d7d027c3a` | A | The logarithmic term is 1/3. For t=1/3 radians, sin(t)<t; since 0<t<1, t<t^0.9. Thus a<c<b. |
| `b5fff84d72cbcc3d` | D | The quadratic is (x−2)²+1. Its minimum requires m≥2. Its value at −1 is 10 and it next reaches 10 at x=5. Hence 2≤m≤5. |
| `339697cdcd19840f` | C | Reflection across x=5 gives f(9)=f(1) and f(13)=f(−3). Strict decrease gives f(1)<f(−1)<f(−3). If “decreasing” permits equal values, a constant function is a counterexample to all four strict orderings. |
| `8f18f2f577785352` | B | Write a=log₃2; 0<a<1 gives 0<a²<a. Also log₄(2/3)<0, so c<b<a. |

## Timing and reproduction

The 32 synthesized questions use integer squares plus five and four distinct, shuffled numerical options. Half of the submissions select a different numerical option. Both operands are parsed in each comparison. The previous engine abstained on all 32. The new engine decided all 32 correctly with zero false accepts or rejects. Math-Verify 0.9.0 with its string-extraction configuration and text fallback disabled abstained on all 32. These are measurements of the specified final-choice format on one Windows host. [Timing, memory, versions and input hash](choice-conclusions-timing.json) · [Benchmark driver](choice_conclusion_timing.py)

| Engine | Median / p95 | Pairs/s | Peak process memory |
|---|---:|---:|---:|
| Previous development build | 1.7 / 1.8 µs | 512,821 | 27.25 MiB |
| New development build | 1.9 / 2.0 µs | 463,097 | 27.45 MiB |
| Math-Verify 0.9.0 | 16.9 / 29.8 µs | 56,899 | 64.82 MiB |

Build the preceding branch head `81b5afd9a844d9b9b47cd13bf1904565fb5a7fbd` and the candidate in separate Python environments with `maturin develop --release --locked`. Install PyArrow 26.0.1 and psutil 7.2.2 in both. The timing comparison also uses Math-Verify 0.9.0 in the candidate environment. The replay checks all 20 Parquet digests. Pass `--review` with a local output path to save the changed development questions and generations. [Dataset manifest](openr1-v010-shards.json)

~~~sh
python -m verimath check-labels examples/choice-conclusions.jsonl
python -m pytest -q tests/test_choices.py tests/test_choice_sentences.py tests/test_extraction.py
python benchmarks/choice_conclusions.py data/openr1/all --previous-python /path/to/previous/python --output development.json
python benchmarks/choice_conclusion_timing.py --previous-python /path/to/previous/python --output timing.json
~~~
