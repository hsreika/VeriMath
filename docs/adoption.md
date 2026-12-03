# Research adoption and launch materials

### Technical release note

VeriMath v0.1.0 brings the same exact mathematical grading engine to Python, Rust, JavaScript and the command line. It handles declared mathematical domains, reports where parsing failed and lets evaluation pipelines keep uncertain answers separate from incorrect ones. The first complete OpenR1 baseline covers 456,559 responses to 225,129 question rows. The verifier decided 48.74% under its documented rules. Reproduce the result or try a pair in the published browser engine. [Baseline](../benchmarks/stable.md) · [Playground](https://hsreika.github.io/VeriMath/)

The mobile walkthrough grades a difference, a match and an unsupported expression, then finds the migration guide in documentation search. [Play the walkthrough](https://raw.githubusercontent.com/hsreika/VeriMath/3624b99885f6f943c2e79d90108fee521429bd9b/examples/stable-playground.mp4)

### Proposed OpenR1 and TRL integration

Offer a selectable exact-grading reward function that accepts the existing `solution` and conversational `completions` columns. Expose the decided fraction alongside reward, and preserve `None` for undecided math. Surface operational failures during evaluation. Compare both backends on the held-out data and manually review disagreements before suggesting a reward-policy change. The proposal can be tried locally with `verimath.compat.accuracy_reward` and the existing native TRL adapter. [Migration example](compat.md) · [Trainer integration](python.md#using-trl)

### Proposed veRL integration

Offer VeriMath as an optional reward callback with no change to the framework default. Supply the score, native status and decided flag. A deployment that requires scalar rewards chooses its ungraded policy explicitly. Validate a CPU reward manager before incorporating the scorer into distributed rollouts. [Callback and validated configurations](verl.md)

### Citation and reproducibility

Cite the exact software version and commit, the dataset revision, the extraction policy, and any question-specific rubric. Include whether the metric counts or excludes ungraded responses. The repository ships CFF metadata for citation tools and Pages serves a machine-readable documentation index and original Markdown for every guide. [Citation metadata](https://github.com/hsreika/VeriMath/blob/main/CITATION.cff) · [Machine-readable index](https://hsreika.github.io/VeriMath/llms.txt)

Tools reading the Markdown can follow relative links to download the cited benchmark results, programs, examples and terminal recordings. The stable OpenR1 report includes both its evaluation program and the per-shard verdict hashes. [Stable benchmark report](../benchmarks/stable.md)
