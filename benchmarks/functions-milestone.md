# Functions milestone on OpenR1

VeriMath’s v0.2 development build decided 224,280 of 456,559 model responses (49.12%). Compared with the preceding algebra milestone, it decided 742 previously ungraded responses and sent one previously accepted answer to review. An independent calculation agreed with all 742 new comparisons against the stored keys. Seven of the 24 newly rejected boxes nevertheless gave the requested mathematical answer. [Full replay](functions-milestone-replay.json) · [Status transitions](functions-milestone-transitions.json) · [Independent key comparison](functions-milestone-review.json) · [Source-question audit](functions-milestone-prompts.json)

| Partition | Responses | Published v0.1.1 decisions | Algebra milestone | Functions milestone | Newly matched / rejected | Moved to review |
|---|---:|---:|---:|---:|---:|---:|
| Development | 440,433 | 215,427 | 216,397 | 217,121 | 701 / 24 | 1 |
| Held out | 16,126 | 7,107 | 7,142 | 7,159 | 17 / 0 | 0 |
| Total | 456,559 | 222,534 | 223,539 | 224,280 | 718 / 24 | 1 |

The replay includes every generation for 225,129 question rows in 20 pinned shards. The held-out set contains 7,885 normalized prompts absent from development. The grader sees the stored reference, full completion and existing choice metadata. A decision means the grader established equality or inequality to that reference. The other 232,279 responses went to review. Rubrics requiring an explicit question type, such as periodic families, have separate labelled evaluations. [Split and grading procedure](stable.md#openr1-all-questions-and-generations) · [Previous milestone](algebra-milestone.md) · [Periodic evaluation](periodic.md)

## When the key and the question differ

The equation 25ˣ − 30ˣ = 36ˣ⁺⁰·⁵ illustrates the distinction. With t = (5/6)ˣ, it becomes t² − t = 6. The positive root is 3, so x = ln(3)/ln(5/6). Two responses gave that exact answer. The stored key is −6.03 and the question specifies no rounding rule. The exact grader correctly distinguishes the numbers. A reward based solely on that verdict would penalize both solutions. [Recorded CLI comparison](../examples/functions-milestone.cast)

We reviewed the questions for all 24 new development rejections and the single lost acceptance. Thirteen rejected boxes differed from the solution, seven solved the question, two gave a requested parameter after stating the full expression in prose, one gave another valid branch of an underdetermined problem, and one depended on an unavailable diagram. This selection covers changed rejections. It cannot estimate overall accuracy or false-acceptance and false-rejection rates. [Source-derived checks](functions_prompt_audit.py) · [Per-generation findings and source hashes](functions-milestone-prompts.json)

| Shard / row | Responses | Independent derivation |
|---|---:|---|
| 0 / 10517 | 2 | Both exact solutions of the exponential equation above differ from the rounded key. |
| 1 / 3372 | 2 | Set u = sin x. Minimizing the integral of the absolute deviation of 2u/(1+u²) on [0,1] selects its median at u = 1/2. Subtracting the integral on the lower half from the upper gives ln 2 − 2 ln(5/4) = ln(32/25). Both boxes are correct. The stored expression is negative. |
| 1 / 5886 | 2 | Change of base reduces the expression to ln(56)/ln(28). Both responses state log₂₈(56) in prose and box the parameter 56. The key is the full expression. |
| 2 / 7785 | 1 | Let α be the edge angle to the base and β its angle to the plane through the opposite lateral edge parallel to the base side. For an equilateral base with circumradius R and height h, sin β = (3/2)Rh/(R²+h²) = (3/2)sin α cos α. The given β yields sin²α(1−sin²α) = 8/81. Both sin²α = 1/9 (box) and 8/9 (key) give valid pyramids. |
| 5 / 1455, 10 / 4745, 15 / 4130 | 3 | The dot product of directed edges AB and CD is (BC²+AD²−BD²−AC²)/2 = −63. The smaller angle between the lines has cosine 63/225 = 7/25. All three boxes select its supplement. |
| 5 / 2908 | 1 | In a regular tetrahedron with vertices (±1,±1,±1) of even sign parity, the directions BE and SF can be written (−1,1,2) and (1,1,−2). Their line angle has cosine 4/6. |
| 5 / 2954 | 1 | The axial section is a tangential trapezoid with radii 2r and r. Its slant length is 3r and its horizontal projection is r. The angle has cosine 1/3. |
| 7 / 7233 | 1 | Let u=AB, v=AD and w=BC as vectors. Then u·v=15/2, u·w=−15/2 and v·w=0. The scaled directions u+v and w−u both have length 7 and dot product −40. The requested acute angle has cosine 40/49. |
| 8 / 9064 | 2 | Under independent uniform sampling in the unit square, integrate min(1−x, 2/(9x)) over [0,1]. The switch points are 1/3 and 2/3. The area is 1/3+(2/9)ln 2, as both boxes state. |
| 11 / 8734, 12 / 6548 | 2 | With t=ln x, A=ln 2, B=ln 5, change of base gives (A+t)(4B+t)=(3A+t)(B+t). Hence t/A=B/(2A−3B). Both rational submissions differ. |
| 13 / 1650 | 1 | Verifying the shaded area requires identifying the shaded regions in a missing figure. The box and key differ. |
| 14 / 5747 | 1 | Set the base circumradius and height to one. An apothem direction is (−1/2,0,−1). A normal to the adjacent face is (√3,3,√3). The normalized absolute dot product gives sine 3/5 for the line-to-plane angle. |
| 15 / 4534 | 2 | Scaled directions of the two segments are (−1,−1,−4) and (4,1,−1). Both squared lengths are 18. The smaller line angle has cosine 1/18. |
| 17 / 7522 | 1 | Write t = (3/25)^(3x/25). The two positive roots in the equation sum to 5 and differ by 1/5, so the smaller is 12/5 and t=19/25. The box gives the exact logarithmic solution. The key is rounded. |
| 17 / 9436 | 1 | Denote the vertical edge by c and the common horizontal direction of the diagonals by an edge of length a. The first diagonal has length c and the second makes 30° with c, giving a²=c²/3. Their smaller angle has cosine a²/(c√(a²+c²))=√3/6. |
| 18 / 11115 | 1 | Set t=tan(x/2). The integrand including the differential becomes (1−t)/(1+t) dt from 0 to 1/2. Integration gives 2 ln(3/2)−1/2. This prompt also occurs on a development shard. |

The lost acceptance is shard 0, row 5834, generation 1. The prompt asks which number squares to 24 × 25 × 26 × 27 + 1. The response correctly says that N is the square of a boxed 649. The more conservative extractor detects “the square of” and sends the box to review. The same wording can introduce a partial answer when another question asks for N itself. The grader sees a reference and response, without the fill-in prompt. [Boxed-operand behavior](boxed-operands.md)

## Independent checks and timings

The key reviewer reads a single final box with the existing independent extraction helper. A separate bounded grammar evaluates its scalar and the key using exact rationals, radicals, principal angles and logarithms of positive rationals. Factoring small positive integers establishes logarithm identities. For angles, identical sine and cosine imply equality once an outward-rounded enclosure places the difference strictly between −2π and 2π. A difference interval excluding zero establishes inequality. Each held-out comparison used the same reviewer and produced aggregate counts. The manual question audit used development prompts only. [Independent reviewer](functions_milestone_review.py)

MATH-500 produced 36 matches to 500 worked solutions. All 366 rational positive controls and 366 negative controls passed. On OlympiadBench, 501 of 573 eligible keys matched themselves and one worked solution matched. The Khan Academy equation exercise gave 324 matches, 324 rejections of altered solutions and 324 counterexamples confirmed by substitution. [MATH-500](functions-milestone-math500.json) · [OlympiadBench and Khan Academy](functions-milestone-external.json)

The focused inverse-angle benchmark used 24 labelled pairs. The development build and Math-Verify 0.9.0 both decided all 24 correctly. Their recorded median / p95 times were 12.4 / 16.0 µs and 9.86 / 17.41 ms respectively. On a separate set of 24 periodic-family pairs, the development rubric correctly decided 24 and Math-Verify abstained on 24. These are short, warm comparisons on the recorded Windows host. Each original report gives the versions, inputs, memory and timing procedure. [Inverse-angle measurements](inverse-trig.md) · [Periodic-family measurements](periodic.md) · [Logarithm measurements](logarithms.md)

## Reproduce

Build the development engine at `6f9c306e41cb44e4041801518b2206bdec63aaa8` and the algebra baseline at `efc04a09b03d0c1d1fd7039cd5fc7a2ac9834ea4` in separate environments with `maturin develop --release --locked`. The manifests for these development builds identify version 0.1.1. The transition report records native binary hashes. Use a third environment for the published 0.1.1 wheel. The candidate environment used Python 3.12.16, PyArrow 26.0.1, psutil 7.2.2, SymPy 1.14.0, Lark 1.2.2 and mpmath 1.3.0. Use the benchmark drivers from this report's checkout. [Pinned inputs and installation procedure](algebra-milestone.md#reproduce)

~~~sh
python benchmarks/openr1_full.py data/openr1/all --output replay.json
python benchmarks/openr1_compare.py data/openr1/all --baseline-python /path/to/algebra/python --baseline-report benchmarks/algebra-milestone-replay.json --review data/development-changes.jsonl --output transitions.json
python benchmarks/functions_milestone_review.py data/development-changes.jsonl --transitions transitions.json --directory data/openr1/all --baseline-python /path/to/algebra/python --output review.json
python benchmarks/functions_prompt_audit.py data/openr1/all data/development-changes.jsonl --output prompts.json
python benchmarks/math500.py data/test.jsonl --baseline-python /path/to/published/python --output math500.json
python benchmarks/external_algebra.py data/OE_TO_maths_en_COMP.parquet data/linear_equations_1.html --baseline-python /path/to/published/python --output external.json
~~~
