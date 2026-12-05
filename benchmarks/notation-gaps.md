# How much of the remaining gap is notation?

The development build at 690d5c4 decided **218,593 of 440,433** pinned OpenR1 development generations. These two experiments reran the original grader before testing changes to its inputs. Neither experiment contributes decisions to the release total. Neither reads held-out generations. [Milestone ledger](v0.2.0.md)

## TeX layout and missing units

Across 4,662 development abstentions, a screening program replaced known layout commands with spaces in a complete reference or inside a single terminal submission box. It preserved the rest of each completion and the original choice rubric. The altered inputs produced **296 hypothetical decisions on 186 distinct prompts**. Most came from a blank upright text span. [Transitions, locators and fingerprints](notation-gaps-development.json) · [Screening code](notation_gaps.py) · [AMS math spacing commands, section 4.2](https://www.latex-project.org/help/documentation/amsldoc.pdf)

| Affected notation | Matches | Mismatches |
|---|---:|---:|
| Blank upright span immediately before an exponent | 0 | 102 |
| Other blank upright span | 153 | 13 |
| Thin space | 21 | 7 |

A source question gives perimeter difference 8 cm and area difference 16 cm² for two squares. The side difference is 2 cm and the side sum is 8 cm. The sides are 5 cm and 3 cm, so the requested sum of areas is **34 cm²**. The stored key is $34\mathrm{~}^{2}$ and the submitted box contains 34. Erasing the span attaches the exponent to 34, giving 1,156 and a false rejection. The original grader abstains. The 102 mismatches in the table share a syntax pattern. Each would need its own source check before drawing a correctness conclusion. [Regression check](../tests/test_units.py)

The same screen also counted ungraded reference/terminal-box pairs containing matching syntax markers. It found 1,138 with the same non-default letter starting a relation, 199 with possible unit labels, 52 with matrix environments, 44 with explicit disjunctions and 37 with a leading plus-minus on both sides. These markers can overlap. They establish neither a valid parse nor a complete answer.

## Supplying a missing variable declaration

A second experiment selected 24,471 abstentions whose keys contained one candidate lowercase ASCII letter. It excluded x, e and i, retained punctuation and passed the entire original completion unchanged. The experimental verifier received the selected letter as its variable. This is **extra grading information inferred from the key**. The release protocol does not supply it. [Counts by letter, binary hash and question locators](variable-gap-development.json) · [Screening code](variable_gap_screen.py)

| Reference form | Hypothetical matches | Hypothetical mismatches |
|---|---:|---:|
| Expression | 2,068 | 108 |
| Equation or inequality | 1,028 | 48 |
| Bare letter | 466 | 14 |
| Explicit membership | 128 | 7 |
| **Total** | **3,690** | **177** |

The 3,867 hypothetical decisions cover 1,681 distinct prompts. Three source checks illustrate why their meaning differs.

- **Real parameter range.** In dce4e8051b376211 the question explicitly asks about real $a$. The function $x^2-4x+a$ decreases on $[0,1]$, so its minimum is $a-3$. Its nonnegativity throughout that interval is equivalent to $a\ge3$. A caller with that question can legitimately declare the parameter. The benchmark grader receives the reference and completion without this declaration.
- **Missing part of an answer.** In 98d5963180f169f8 the source asks for both the nth roots of unity and the sum of their nth powers. Those roots are $\exp(2\pi i k/n)$ for $0\le k<n$, and their nth powers sum to $n$. The stored key consists solely of $n$. Matching that key cannot certify both requested parts.
- **A mathematically correct endpoint would be rejected.** In cca9a16ee71c22f8 the curve is $f(x)=ax-x^3$ on $[1/2,1]$. For distinct $u,v$ in this interval, its secant slope is $a-(u^2+uv+v^2)<a-3/4$. At $a=7/4$ every secant has slope below 1. For $a>7/4$, distinct points sufficiently close to $1/2$ have secant slope above 1. The correct parameter range includes $7/4$. The key excludes it and the submitted interval includes it.

Named relations were the most frequent of the five paired notation markers. A narrower implementation can require both operands to identify the same parameter and certify the predicate on their shared domain. A bare interval in the submission can still leave an integer or real domain unspecified. Those cases need independent treatment.

## Reproduction

Use the pinned 20-shard dataset and research environment from the [baseline](stable.md). Both programs validate the shard manifest and apply the frozen development split. Keep the local review file containing full generations outside version control.

```sh
python benchmarks/notation_gaps.py DATA --output notation-gaps-development.json
python benchmarks/variable_gap_screen.py DATA --review LOCAL_VARIABLE_CASES.jsonl --output variable-gap-development.json
```
