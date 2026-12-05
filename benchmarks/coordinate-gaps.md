# What matching coordinates can certify on OpenR1

On the pinned development partition, **3,767 abstaining responses across 1,724 prompts** had a bare parenthesized pair in both the key and the final box, with equal exact entries in order. Another **672 responses** matched triples or longer records. The screen parsed entries independently with integer arithmetic or SymPy, preserved the enclosing parentheses, and read only one terminal box. The original verifier saw the entire response. None of these counts increases release coverage. [Counts by arity and locator fingerprint](coordinate-gap-development.json) · [Reproduction program](coordinate_gap_screen.py)

## One key can mean two different things

Two source questions use the same stored pair `(0,1)`. Their correct answers have different mathematical types.

- **Focus of a parabola, `40a9b4b5bfd9`.** Comparing x² = 4y with x² = 4py gives p = 1. The focus is the point (0,1).
- **Nine zeros of a periodic function, `5d22d7cacfce`.** Oddness and period four force zeros at −4, −2, 0, 2 and 4. On (0,2) an additional zero must satisfy x² = 1−a, with a > 0. Exactly when 0 < a < 1, oddness and periodicity give one additional zero in each of the four open subintervals of [−4,4]. The answer is the open interval (0,1).

This distinction matters even if a candidate identifies its own meaning explicitly. A submission that gives a parabola's focus could carry the exact numbers in the interval key. Under the original protocol, the verifier receives that key without the source question. A trusted task schema can select the existing `tuple` or `interval` rubric. [Answer types](../docs/semantics.md#declaring-the-answer-type)

## One solution and all solutions

- **One positive integer solution, `f6b1ce01d734`.** The key gives (225,5) for x²−2x−2007y² = 0. The same equation is (x−1)²−2007y² = 1. Squaring 224+5√2007 yields 100351+2240√2007, so (100352,2240) is another valid submission. A rejection based solely on the difference from the stored pair would be incorrect.
- **All real solutions, `caf129855f26`.** A symmetric system gives x+y+z = 13/3, xy+yz+zx = 13/3 and xyz = 1. Its three entries are roots of (t−1)(t−3)(t−1/3). All six permutations of (1,3,1/3) solve the system. The key and box contain one ordering. The response states the other permutations in its prose. Removing the prose would erase part of the answer.

## A polynomial can omit an equality condition

Prompt `1c41d4e70fd3` asks for the maximum sum of squared pairwise distances between n unit-circle vertices **and** when it is attained. For position vectors vᵢ, expansion gives Σᵢ<ⱼ ‖vᵢ−vⱼ‖² = n²−‖Σᵢ vᵢ‖². The maximum is n² and the equality condition is zero vector sum. A regular polygon attains it. A non-square inscribed rectangle also attains it. For example, take the two antipodal pairs through (1,0) and (3/5,4/5). The stored polynomial n² omits the requested condition. The recorded response mentions regular polygons. A comparison of the polynomial alone cannot certify the characterization. The reproduction program checks the rectangle and both Diophantine witnesses with exact rational arithmetic. [Polynomial screen](named-polynomials.md#original-protocol-development-replay)

The same development pass counted keys starting with an explicit list of variable names followed by an equals sign, such as `(x,y) = …`. Across 1,133 abstaining generations with such a key, 15 had a terminal box beginning with a named list and an equals sign. This is a narrower opportunity for verification of complete named records. The count includes parametric families and lists with multiple solutions.

To reproduce the screen, install development commit `a927e758` in the research environment described in the [pinned baseline](stable.md) and run `python benchmarks/coordinate_gap_screen.py DATA --output coordinate-gap-development.json`. It validates the dataset digests and applies the development partition before examining responses. Source identifiers above are prefixes of normalized question hashes.
