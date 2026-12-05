# What exact radicals changed on OpenR1

The v0.2 development engine decided **223,112 of 456,559 generations (48.87%)**, up from **222,534 (48.74%)** with the published v0.1.1 wheel. The increase was 0.13 percentage points. Every previously decided generation kept its verdict. Of the 578 new decisions, 552 submissions matched the supplied scalar key and 26 differed. An independent exact calculation agreed on all 578. The remaining 233,447 generations received an abstention. [Complete replay](radical-milestone-replay.json) · [Row-by-row comparison totals](radical-milestone-transitions.json) · [Independent review](radical-milestone-review.json)

| Partition | Generations | v0.1.1 decisions | Development decisions | New matches | New differences |
| --- | ---: | ---: | ---: | ---: | ---: |
| Development | 440,433 | 215,427 | 215,988 | 536 | 25 |
| Held out | 16,126 | 7,107 | 7,124 | 16 | 1 |

The replay used all 225,129 question rows across 20 checksum-verified shards. It preserved the existing extraction policy, question-derived choice rubric and resource limits. Both engines reported 1,150 resource-limit abstentions. The previous full checkpoint decided 222,751 generations, so 361 of the additional decisions appeared since that checkpoint. The default replay supplies no extra variable or assignment declarations. [Stable baseline and partition definition](stable.md#openr1-all-questions-and-generations) · [Previous checkpoint](trig.md#dataset-replay) · [Cube-root timings and CLI recording](radicals.md#signed-cube-roots-and-rational-powers)

## How we checked the changed answers

The independent review extracted a single terminal box from each original response, parsed its value and the stored key with a separate numerical grammar, and compared the two with SymPy exact arithmetic. It uses real roots and determines whether an algebraic difference vanishes from its minimal polynomial. It abstains when extraction, domain checks or exact comparison fail. The grammar was frozen after reviewing development cases. The held-out run used the same grammar, checked the original split fingerprint and reported only aggregate counts. No upstream correctness labels entered this calculation. [Review program](radical_milestone_review.py) · [Oracle versions and source hashes](radical-milestone-review.json)

Two development questions illustrate the scope of the result.

- On shard 0, row 3179, the product of the six face areas of a rectangular prism is 14,641. For side lengths a, b and c, that product is (abc)⁴. The volume is 11. The submitted value 11^(2/3) differs, so the new rejection is justified.
- On shard 0, row 931, the question asks for a simplified value **and a generalization**. The key supplies only the scalar 1 + ⁴√5. A scalar match checks that part. Evaluating the requested generalization requires an additional rubric. [Earlier question-level review](radicals.md#six-original-model-responses)

These counts describe decisions on generations. Multiple generations may share a question or answer. Estimating question-level accuracy or population-wide false acceptance and rejection rates would require independently adjudicating a representative sample of questions, including unchanged decisions and abstentions.

## Checks outside OpenR1

| Workload | v0.1.1 | Development |
| --- | ---: | ---: |
| MATH-500 original worked solutions with a decided answer | 36 / 500 | 36 / 500 |
| MATH-500 independently constructed rational controls graded correctly | 732 / 732 | 732 / 732 |
| OlympiadBench eligible worked solutions with a decided answer | 1 / 573 | 1 / 573 |
| OlympiadBench eligible keys accepted when supplied as their own answers | 496 / 573 | 500 / 573 |
| Khan Academy generated equation controls graded correctly | 648 / 648 | 648 / 648 |

MATH-500 reproduced the same per-solution verdict hash. OlympiadBench changed some abstention diagnostics, and both engines graded all 890 rational controls correctly. Both also supplied valid counterexamples for all 324 unequal Khan Academy controls. The external workloads therefore give evidence about presentation, scalar parsing and exact comparisons separately. Cross-dataset prompt overlap was unmeasured. [MATH-500 results](radical-milestone-math500.json) · [OlympiadBench and Khan Academy results](radical-milestone-external.json) · [Exercise construction and exclusions](external-algebra.md)

## Reproduce the milestone

Use the driver files from this report and build the development engine at `bf2073673e2ccf850dac06fccffc3ab8d77b654b` using `maturin develop --release --locked`. Install `pyarrow==26.0.1`, `sympy==1.14.0` and `lark==1.2.2` in the development environment. In a separate environment install the published `verimath==0.1.1` wheel and `pyarrow==26.0.1`. Both packages report version 0.1.1. The transitions file records the SHA-256 of each installed native module. The original development responses in the local review file can be regenerated from the pinned data. [OpenR1 download procedure](stable.md#openr1-all-questions-and-generations) · [MATH-500 input](https://huggingface.co/datasets/HuggingFaceH4/MATH-500/resolve/6e4ed1a2a79af7d8630a6b768ec859cb5af4d3be/test.jsonl) · [OlympiadBench and Khan Academy inputs](external-algebra.md#reproduce)

~~~sh
python benchmarks/openr1_full.py data/openr1/all --output replay.json
python benchmarks/openr1_compare.py data/openr1/all --baseline-python /path/to/published/python --review data/development-only.jsonl --output transitions.json
python benchmarks/radical_milestone_review.py data/development-only.jsonl --directory data/openr1/all --baseline-python /path/to/published/python --transitions transitions.json --output review.json
python benchmarks/math500.py data/test.jsonl --baseline-python /path/to/published/python --output math500.json
python benchmarks/external_algebra.py data/OE_TO_maths_en_COMP.parquet data/linear_equations_1.html --baseline-python /path/to/published/python --output external.json
~~~

The full test run included the corrected reciprocal-square-root regression at `834864f`. All 19 jobs in the main verification workflow and all five jobs in the JavaScript workflow passed. [Rust, Python and packaging checks](https://github.com/hsreika/VeriMath/actions/runs/47278688409) · [JavaScript and browser checks](https://github.com/hsreika/VeriMath/actions/runs/47278744495)
