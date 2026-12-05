# Grading worked competition solutions and algebra exercises

The v0.1.1 wheel and the fractional-root development build were checked on three external sources. The source format made a large difference. An exact rational key can be easy to compare while its full worked solution contains no standalone final answer the extractor can identify. [MATH-500 replay](radicals.md#math-500-external-check) · [OlympiadBench and Khan Academy results](external-algebra-v011.json)

| Source and task | Result for both builds | What the check establishes |
| --- | --- | --- |
| MATH-500, all 500 supplied solutions | 36 matches and 464 abstentions | Coverage and agreement with the stored final answer under the default completion policy |
| OlympiadBench, English text-only competition mathematics | 1 match and 572 abstentions on 573 eligible solutions | Coverage with the published answer-type metadata and the original solution text |
| MATH-500 and OlympiadBench rational controls | 732/732 and 890/890 correct | Exact equivalence or difference from a rational key under a known perturbation |
| Khan Academy one-step multiplication and division equations | 324 equivalent and 324 different assignments, with all 324 counterexamples verified | Real solution-set equality and independent witness membership over every parameter combination in one exercise |

## OlympiadBench

Giving the verifier just the original key provides a separate measure of parser coverage. Both engines recognized 408 of 500 MATH-500 keys when each key was compared with itself. On the 573 eligible OlympiadBench keys, the stable engine recognized 496 and the development engine recognized 498. This measures representability. A key can be representable and still be incorrect.

For the two additional OlympiadBench keys, IDs 2640 and 3081, we independently moved the positive coefficient under the root. The identities are 2√53 = √212 and 5√17 = √425. The development engine accepted both alternative forms and rejected each after adding 1/101. The published wheel abstained on all four comparisons. [Per-case outcomes](external-algebra-v011.json)

The pinned file contains 674 records. We excluded 93 marked multipart and eight further records requiring unit or tolerance configuration. For the remaining 573, we supplied the original single key and concatenated the original solution paragraphs in order. Tuple and interval questions received those declared types. Numerical and expression questions used the default mathematical domain. The authors' solution paragraphs are worked derivations. They frequently lack a final declaration recognized by VeriMath. In 481 cases, the first diagnostic was an unrecognized word, function or command on the submission side. The same 573 verdicts were reproduced by both engines. [Data and schema](https://huggingface.co/datasets/Hothan/OlympiadBench/tree/91184b52131e7fc9455fef848035173aea8cc01a/OlympiadBench/OE_TO_maths_en_COMP) · [Benchmark authors' evaluation protocol](https://github.com/OpenBMB/OlympiadBench)

For 445 eligible numerical keys with a plain integer, decimal or braced rational form, Python Fraction generated the reduced rational and then added one unit in its denominator. Each engine correctly accepted the former and rejected the latter. These controls measure numerical comparison. They do not establish that the original answer key solves its word problem. We have not measured overlap with OpenR1.

## Khan Academy

The archived one-step equation exercise contains four templates, with the variable on either side of a multiplication or division equation. The driver reads the template, answer rule and parameter ranges from the original HTML after checking its SHA-256. It substitutes every permitted coefficient and right-hand value, each an integer from 2 through 10. It checks the exact rational solution and a second assignment one unit larger. For each claimed difference, it substitutes the verifier's returned rational witness into both equations and independently checks both membership flags. This exercises all 324 generated instances of this exercise. The website's renderer and student-input widgets were outside the test.

The reproduction program reads an upstream copy supplied by the researcher. Khan Academy documents separate licenses for the framework and exercise content. The repository stores the protocol, hashes and aggregate results. [Original exercise](https://github.com/Khan/khan-exercises/blob/9cd98eefcc8907de15f0c01fdd9bbd6750620763/exercises/linear_equations_1.html) · [Upstream licensing](https://github.com/Khan/khan-exercises/blob/9cd98eefcc8907de15f0c01fdd9bbd6750620763/README.md#licensing)

## Reproduce

Download the two pinned inputs to a local data directory. Install PyArrow 26.0.1 in both Python environments and build the development wheel with the locked Rust dependencies. Install `verimath==0.1.1` in the published environment. Both processes independently read and validate the original inputs. The report includes the native module hashes and SHA-256 of the per-record OlympiadBench verdicts. [OlympiadBench Parquet](https://huggingface.co/datasets/Hothan/OlympiadBench/resolve/91184b52131e7fc9455fef848035173aea8cc01a/OlympiadBench/OE_TO_maths_en_COMP/OE_TO_maths_en_COMP.parquet) · [Khan Academy HTML](https://raw.githubusercontent.com/Khan/khan-exercises/9cd98eefcc8907de15f0c01fdd9bbd6750620763/exercises/linear_equations_1.html) · [Driver](external_algebra.py)

~~~sh
python benchmarks/external_algebra.py data/OE_TO_maths_en_COMP.parquet data/linear_equations_1.html --baseline-python /path/to/published/python --output external-algebra.json
~~~
