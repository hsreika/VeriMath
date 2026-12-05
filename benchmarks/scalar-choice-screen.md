# Scalar conclusions containing a boxed choice letter

A development-only screen found **5,484 abstaining generations on 3,390 distinct prompts** with an existing choice alphabet, a single readable boxed letter and a closing sentence of the form “the value of [math] is [letter].” The stored and submitted labels matched 5,471 times and differed 13 times. The release protocol supplies the choice alphabet to the verifier. The benchmark question often includes a mapping from letters to mathematical values that the grader never sees. [Counts and locator fingerprint](scalar-choice-screen.json) · [Screening program](scalar_choice_screen.py)

In 5,456 cases the preceding visible text contained no literal “option A” or “choice A” construction for any declared letter. Seventeen named only the selected letter in that form and 11 named another letter or several letters. The screen counts occurrences of those phrases. A reference to an option can also reject it or discuss it conditionally.

| Normalized prompt | Independent source check |
|---|---|
| `310d094bd82d` | In 1, −5, 9, −13, …, each of the first seven pairs sums to −4 and the fifteenth term is 57. The sum is 29, which option B represents. |
| `d58229075b86` | The question requires a and c to be positive integers and asks for a common prime root p. For a positive prime, p²+ap+18 is strictly positive. The first equation has no such root. One response and the key both select C, which gives negative c. A second response selects D by taking absolute values. Neither selection solves the printed problem. |
| `cfa979371d47` | Set t=x+3, so P(t)=(t−2)⁴(t+1)⁸. The sum of all even coefficients is (P(1)+P(−1))/2=128. Subtract P(0)=16 because the question starts at degree two. Option D gives 112. A response selecting C retained the constant term. |

These records contribute zero new decisions. Any future use of option contents would require an explicit, separately measured rubric. A selection made unambiguously in the response can be evaluated under the existing protocol. The screen can be reproduced with the development wheel from the [exponential-value replay](exponential-values-development.json) and the [pinned dataset](openr1-v010-shards.json).

~~~sh
python benchmarks/scalar_choice_screen.py DATA --output screen.json
~~~
