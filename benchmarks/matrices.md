# Exact matrix arithmetic on the development branch

VeriMath can compare exact rectangular matrices and evaluate sums, differences and ordered products. The rubric `answer_type="matrix"` specifies that dimensions and individual entries determine correctness. In automatic grading, identical matrices match. Different matrices go to review because a problem can accept several bases, eigenvectors or parametrizations. [Mathematical semantics](../docs/semantics.md#exact-matrices-on-the-development-branch) · [28 labelled examples](../examples/matrices.jsonl) · [Recorded CLI demonstration](../examples/matrices.cast)

## Development evidence

A screen of development abstentions found 52 generations whose key and terminal box both contain matrix notation. These include sets of matrices and systems of solutions. On the original 440,433 development generations, the new parser added four matches and preserved every earlier decision. An additional 84 cases received a more specific abstention. The development total is **218,614**. The held-out partition remains reserved for the frozen evaluation. [Full development counts and hashes](matrices-development.json) · [Screen definition](notation-gaps.md) · [Milestone ledger](v0.2.0.md)

All four new verdicts were checked against the complete source questions. An independent parser read each reference and terminal box, and SymPy solved all three distinct prompts directly. For prompt `1e163734057e` the ordered product has rows (5, 3, 14) and (17, 5, 6). For `e73c52d0194d` the cube has rows (−35, 30) and (−45, 10). Two generations concern `cdf899511825`. Multiplying the inverse of the given inverse product on the right by the inverse of the given second factor gives the diagonal matrix with entries 4 and 1. Each response also passed controls for a changed entry and a conflicting answer declaration. [Independent calculations and audit](matrices.py)

## Focused timing and reproduction

On 32 exact 2 × 2 matrix products and differences, the development build and Math-Verify 0.9.0 accepted all 32 identities. The preceding VeriMath build abstained on all 32. The development build's median was 8.95 µs and p95 was 13.3 µs on this machine. These pairs measure successful equivalence checks. The labelled suite separately covers rejection, malformed input, ambiguity and limits. On 32 scalar controls with equal numbers of matches and mismatches, median throughput across four interleaved processes per build was 140,013 pairs/s before and 139,983 after. These short-input timings do not measure end-to-end dataset throughput. [Timing records](matrices-timing.json) · [Independent product tests](../tests/test_matrices.py)

Install the previous wheel from `174011e` and the candidate in separate environments. Use the [pinned research dependencies and dataset](stable.md) and an untracked path for source text.

~~~sh
python -m verimath check-labels examples/matrices.jsonl
python -m pytest -q tests/test_matrices.py
python benchmarks/matrices.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/matrices.py DATA --previous-python OLD_PYTHON --timing --output timing.json
~~~
