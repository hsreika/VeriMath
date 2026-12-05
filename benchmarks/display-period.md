# A sentence stop inside a boxed final answer

A response can submit `Final answer: \[\boxed{6/2}.\]`. The development verifier checks the original delimiters, reads the boxed expression and treats the single period as punctuation. This applies to an entire submitted math span or a span introduced by an explicit answer heading. Competing results, a following digit, a factor outside the box and an explicit rounding qualification without a tolerance remain reviewable. [Labelled examples](../examples/boxed-operands.jsonl) · [Recorded CLI session](../examples/display-period.cast)

## Coverage and independent checks

The previous build decided 218,686 of the 440,433 OpenR1 development generations. The new build decides **218,708**, adding 22 matches across 21 distinct prompts. All previous definitive decisions kept their verdicts. An independent reader located the submitted expressions and checked them with exact scalar arithmetic, rational polynomial identities or real solution sets. Each changed response also passed a conflicting-declaration control. The held-out partition remains reserved for the frozen evaluation. [Transitions and artifact hashes](display-period-development.json) · [Independent audit](display_period.py) · [Milestone ledger](v0.2.0.md)

Three source checks illustrate the mathematics in the first three distinct changed questions.

- For `c651bd693b57` the integrand is the derivative of `log(x⁴/(x⁴+3x+1))` on [1, 2]. Evaluating at the endpoints gives `log(80/23)`.
- For `e51e3f38ed4d` differencing consecutive cube sums gives `aₖ−1 = 3k(k−1)`. The reciprocal sum telescopes to `(1−1/2017)/3 = 672/2017`.
- For `384299e6d144` the numerator and denominator of the limit both vanish at 2. Their derivatives there are 1/3 and π/2, giving `2/(3π)`.

## Why the broader extraction stays in review

Moving the period outside every eligible terminal math span would produce 261 matches and two mismatches. Of those 263 cases, 22 pass the final-answer rule. The other 241 remain in review. We checked both mismatches against the source questions. [Screen counts and question locators](display-period-screen.json)

**Rounding.** Prompt `e28c5f07b202` asks for the minimum to the nearest hundredth if needed. Put `s = x+4y`. Completing the square in the numerator gives `125(y−(8s+5)/25)² + s²/5 + 63`. The positive denominator `(9−s²)^(5/2)` is at most 243. Equality is attained at s = 0 and y = 1/5. The stored exact value 7/27 and the submitted 0.26 satisfy the two requested representations. The original benchmark supplies no rounding rule.

**Incorrect reference.** Prompt `06835983726d` gives a differentiable involution f of [0, 1] with f(0) = 1 and stores zero as the integral of `(x−f(x))²⁰¹⁶`. Write `g(x) = (x−f(x))²⁰¹⁶`. Then `g(f(x)) = g(x)` and `f(1) = 0`. For an antiderivative G of g, the derivative of `G(x)−G(f(x))` equals the derivative of `(x−f(x))²⁰¹⁷/2017`. Evaluating the differences at 0 and 1 gives twice the integral as 2/2017. The submission's 1/2017 is correct. The simple example f(x) = 1−x also disproves the zero key directly.

## Timing and reproduction

On 68 labelled extraction controls the candidate accepted 24, rejected five and correctly abstained on 39. The previous build abstained on seven of the 29 decidable controls. Median latency rose from 1.7 to 1.9 µs and p95 from 3.2 to 3.3 µs on these short inputs. The two builds agreed on a separate 260-response replay from the beginning of development shard zero. [Measurements and fixture hash](display-period-timing.json)

Install the previous wheel from `8c140de` in a separate environment. Use the [pinned corpus and research dependencies](stable.md) and an untracked path for the changed responses.

~~~sh
python -m verimath check-labels examples/boxed-operands.jsonl
python benchmarks/display_period.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/display_period.py DATA --screen --output screen.json
python benchmarks/boxed_operands.py --baseline-python OLD_PYTHON --candidate-python PYTHON --shard DATA/train-00000-of-00020.parquet --questions 128 --rounds 51 --output timing.json
~~~
