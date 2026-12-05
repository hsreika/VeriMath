# Reading a boxed choice after a mathematical result

With a declared choice alphabet, the development verifier reads both sentences in `We obtain \(f(2)=5\). The correct answer is \boxed{C}.` It compares C with the key. The calculation can also state a count of real roots or a range for a named parameter. An unfinished relation, a qualified answer, a competing option or another box can still send the response to review. The correctness of a submitted proof is a separate evaluation. [Labelled cases](../examples/choice-conclusions.jsonl) · [Recorded CLI session](../examples/computed-choices.cast)

## What changed on OpenR1

On all 440,433 development generations, 72 prior abstentions became matches across 66 distinct prompts. Every previous decision kept its verdict. The new development total is **218,686 (49.65%)**. An independent reader decoded the submitted label and reference for every change. For each response the verifier also accepted the submitted label as its key, rejected a different in-alphabet key and abstained when an earlier final declaration conflicted. The original scorer received the full response and existing choice metadata. [Replay, controls and fingerprints](computed-choices-development.json) · [Protected split and release gate](v0.2.0.md)

The following source checks use the first four distinct changed prompts in dataset order.

| Prompt hash prefix | Calculation from the question | Option |
|---|---|---|
| `407e31b3c5d9` | The range of `x²−2x` on [−1, 2] is [−1, 3]. The range of `ax+2` for a > 0 is [2−a, 2+2a]. The latter covers the former exactly when a ≥ 3. | D |
| `8bc52af08840` | In the isosceles triangle, n/m = 2 cos 10°. The triple-angle formula gives (n/m)³ − 3(n/m) = 2 cos 30° = √3, so the two expressions are equal. | C |
| `232394fbf1d8` | Since the reciprocals form the stated harmonic sequence, the original terms form an arithmetic sequence. Its 20 terms sum to 200. Each of its ten symmetric pairs, including the fifth and sixteenth terms, sums to 20. | B |
| `61246720bffe` | The reciprocal branch gives f(2) = 1/2 and the affine branch gives f(1/2) = 0. | A |

## Timing and reproduction

In 32 short shuffled-option submissions, VeriMath correctly accepted 16 and rejected 16. The preceding development build and Math-Verify 0.9.0 with string extraction abstained on all 32. Candidate median latency was 1.7 µs and p95 was 1.8 µs. On a separate sample of 256 complete development responses, all verdicts were unchanged. The two builds measured 74,725 and 74,721 pairs/s respectively across four interleaved processes per build. [Focused measurements](computed-choices-timing.json) · [Full-response measurements](computed-choices-context-timing.json)

Build the previous wheel from `bc5d805`, install it in a separate environment and use the [pinned dependencies and corpus](stable.md). Store full changed responses in a local untracked file.

~~~sh
python -m verimath check-labels examples/choice-conclusions.jsonl
python benchmarks/choice_conclusions.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/choice_conclusion_timing.py --framing computed --previous-python OLD_PYTHON --output timing.json
python benchmarks/choice_context_timing.py DATA --previous-python OLD_PYTHON --output context-timing.json
~~~
