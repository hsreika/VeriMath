# Research archive and reproduction

Use the [current benchmark guide](../benchmarks/README.md) to run a new study. The archive preserves the inputs, expected outcomes, independent readers, dependency versions, recordings and results used for earlier claims. Each link below opens a specific Git revision. The archived source tree is also available as a single download. [Browse the source](https://github.com/hsreika/VeriMath/tree/43603f8f095f6f89624083c78cb4a98267036953) · [Download the snapshot](https://github.com/hsreika/VeriMath/archive/43603f8f095f6f89624083c78cb4a98267036953.zip)

| Topic | Preserved findings and methods |
| --- | --- |
| Answer extraction and rewards | A box can enclose only an operand. Conflicting conclusions and incomplete multipart submissions require review. The historical studies include raw responses, changed decisions and counterexamples. [Boxed operands](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/boxed-operands.md) · [Heading conflicts](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/answer-headings.md) |
| Algebra, functions and structured answers | The independent algebra and function readers separate equivalence to a supplied key from solving the original question. The release report records both new decisions and the previous match withdrawn. [Algebra study](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/algebra-milestone.md) · [Function study](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/functions-milestone.md) · [Release evidence](../benchmarks/evidence/v0.2.0/README.md) |
| Datasets and held-out evaluation | The complete OpenR1 study records question normalization, shard hashes, per-shard verdict fingerprints, abstentions and the held-out partition. AQuA and GSM8K studies use different rubrics and populations. [OpenR1 and stable comparisons](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/stable.md) · [AQuA choice review](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/choice-records.md) |
| Performance, installation and integrations | Timings retain the engine, dataset, platform, cache settings and metric used. The captured TRL rollouts remain test inputs. The two Math-Verify observations have independent upstream provenance. [Benchmark catalogue](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/README.md) · [Upstream validation](../research/validation.md) |
| Demonstrations and release history | All 115 original terminal recordings can be replayed with their matching source. The published release tags preserve version-specific documentation and evidence. [Historical examples](https://github.com/hsreika/VeriMath/tree/43603f8f095f6f89624083c78cb4a98267036953/examples) · [Releases](https://github.com/hsreika/VeriMath/releases) |

## Reproduce a historical study

Use a separate checkout for the original commands. Some historical drivers write a report beside their source; a disposable checkout keeps new measurements separate from the preserved files. Follow the chosen report's interpreter, dependency and dataset pins. The v0.2.0 review also checks the measured native binary's digest, so use the matching wheel recorded by that study.

~~~sh
git clone https://github.com/hsreika/VeriMath.git verimath-research
git -C verimath-research checkout --detach 43603f8f095f6f89624083c78cb4a98267036953
~~~

Historical Pages URLs still serve their original Markdown and linked data, including terminal captures. The site builds these pages from the pinned source and keeps them outside the current search results. Maintained documentation links to the original studies when their methods or observations are relevant.
