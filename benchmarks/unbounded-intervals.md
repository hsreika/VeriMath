# Intervals with an infinite endpoint on OpenR1

In the pinned development split, 1,337 ungraded non-choice responses have a comma and an infinity marker in both the key and one terminal submission box. Giving the grader an extra real-interval rubric produced **820 matches and 39 mismatches across 424 distinct prompts**. A separate reader converted each submitted box and key into a SymPy set and agreed on all 859 comparisons. The release protocol supplies no interval rubric on these prompts. The screen therefore adds **zero** decisions to the milestone. [Counts, source locators and hashes](unbounded-interval-screen.json) · [Independent reader and replay](unbounded_interval_screen.py) · [Release milestone](v0.2.0.md)

## What three mismatches mean mathematically

**A strict inequality on secant slopes can admit its endpoint.** In prompt `c7c923d48d72`, every secant slope of `f(x) = a ln(x) + x²/2` on the positive reals must exceed 4. For a = 4, the derivative satisfies `f′(x) − 4 = (x−2)²/x`. Its integral over every nonzero interval is strictly positive, so every secant slope exceeds 4. Increasing a preserves the property. If a < 4, the derivative at 2 is below 4, and continuity gives an interval with secant slope below 4. The correct range is **[4, ∞)**. The submission includes 4 and the key omits it.

**A stationary endpoint can belong to a strictly decreasing interval.** Prompt `cd5ef74d8bf4` gives `f(x) = (x+1)e⁻ˣ`, so `f′(x) = −xe⁻ˣ`. For any 0 ≤ u < v, integrating the derivative from u to v gives f(v) < f(u). The submitted **[0, ∞)** is the maximal decreasing interval. The key gives the open interval where the derivative is strictly negative. A grading rubric that compares endpoint membership literally would reject the submitted answer.

**A genuine mathematical mismatch has the same benchmark status.** Prompt `026249c05a44` gives f(0) = −1 and f′ − 2f > 4. The function `g(x) = (f(x)+2)e⁻²ˣ` satisfies g(0) = 1 and g′ > 0. Thus f(x)+2 > e²ˣ holds exactly for x > 0. The submission includes every negative x. The stored ray (0, ∞) is correct.

These three cases were selected for mathematical inspection. They do not estimate an error rate for the other 36 mismatches. They show why full set equality with a reference and correctness on the original question are separate measurements. The real-interval rubric remains available to callers who explicitly request it.

## Reproduction

Use development commit `0bd8039` and the research environment and dataset manifest from the baseline. The script verifies the shard hashes and filters shard 18 by the frozen normalized-prompt split before materializing generations. It grades each selected original completion twice, using the ordinary grader and the additional interval rubric. The independent reader compares the exact symmetric difference of the resulting interval sets. [Dataset and environment](stable.md) · [Shared interval reader](quadratic_boundaries.py)

~~~sh
python benchmarks/unbounded_interval_screen.py DATA --output unbounded-interval-screen.json
~~~
