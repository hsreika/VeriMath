# Mathematical contract

One free variable ranges over all real numbers. Its name defaults to lower-case x. Callers can declare a single lower-case ASCII letter for the entire verifier. Both operands use that declaration. For example, with variable t, the expression t+1 denotes a polynomial in Q[t] and x+1 is unsupported. Choosing i or e explicitly makes it the real indeterminate. A variable declaration carries through preparations, batches and witnesses. Comparing prepared answers with different declarations returns inconclusive.

Decimal literals are base-ten rationals. Coefficients use reduced arbitrary-precision fractions subject to a bit budget. The default uses exact arithmetic and preserves variable identity. Callers can select absolute-error grading for numerical questions. In the grammar below, x stands for the declared variable. Cube roots, indexed fourth roots and grouped fraction exponents describe VeriMath v0.2.0.

In v0.2.0, a question can also declare a single Greek letter as its real variable. Pass the Unicode character, for example `variable="θ"`. Both `θ` and `\theta` then refer to that variable in an operand. Its identity carries into cached references, comparisons, and counterexamples. Case and variant glyphs have distinct meanings. For example, `φ` has the command `\varphi`, while `ϕ` has `\phi`. Lowercase π retains its constant value. Without a declaration, the default variable remains x. A quantity such as `10 Ω` needs an appropriate unit rubric. [Examples, notation and measured scope](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/greek-variables.md)

Two complete expressions such as `4n-4` and `-4+4n` can also certify their own affine identity. Each carries the same named symbol, an integer slope and a nonzero integer intercept. A changed symbol or coefficient requires review under this rule. An explicitly configured variable remains available when the question supplies its domain. [Scope, examples and checked results](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/named-affine.md)

In the default exact rubric in v0.2.0, natural logarithms of positive rational arguments and logs with explicit positive rational bases can be compared as final scalar answers. For example, the verifier accepts `ln(6)` against `ln(2)+ln(3)`. The base must differ from one. An unqualified `log(10)` goes to review. [Notation, proof and limits](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/logarithms.md)

VeriMath v0.2.0 also supports polynomial identities in up to eight independent real variables. Declare them with `variables="x,y"` in Python or JavaScript's `{ variables: "x,y" }`. The rule compares rational coefficients exactly and preserves uncertainty for a variable denominator. [Syntax, limits and examples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/multivariate.md)

~~~ebnf
answer    = sum, { rel, sum } | [ "x", membership ], interval, { union, interval } ;
interval  = ("[" | "("), endpoint, ("," | ";"), endpoint, ("]" | ")") ;
endpoint  = sum | [ "+" | "-" ], infinity ;
sum       = product, { ("+" | "-"), product } ;
product   = signed, { ("*" | "/"), signed | adjacent_group } ;
adjacent_group = group, [ "^", exponent ] ;
group     = "(", sum, ")" | "\left", "(", sum, "\right", ")" ;
signed    = ("+" | "-"), signed | coefficient_product | power ;
coefficient_product = decimal, "x", [ "^", exponent ] ;
power     = atom, [ "^", exponent ] ;
atom      = decimal | "pi" | "π" | "\pi" | "x" | group
          | "|", sum, "|" | "abs", "(", sum, ")"
          | "\frac", "{", sum, "}", "{", sum, "}"
          | ("sqrt" | "cbrt"), "(", sum, ")" | "\sqrt", [ "[", ("2" | "3" | "4"), "]" ], "{", sum, "}" ;
exponent  = signed_integer | "{", grouped_exponent, "}" | "(", grouped_exponent, ")" ;
grouped_exponent = signed_integer, [ "/", uint ]
                 | [ "+" | "-" ], "\frac", "{", signed_integer, "}", "{", uint, "}" ;
signed_integer = [ "+" | "-" ], uint ;
decimal   = uint, [ ".", uint ] | ".", uint ;
uint      = digit, { digit } ;
rel       = "=" | "!=" | "<" | "<=" | ">" | ">=" ;
~~~

Whitespace separates tokens. Multiplication accepts an explicit operator. A literal integer or decimal coefficient can also precede the declared variable. For example, `-2x^2` means `-2*(x^2)`. Whitespace between coefficient and variable is optional. A slash earlier in the same product makes juxtaposition ambiguous, so write `(1/2)*x` for half of x. The alternative `1/(2*x)` has a variable denominator. On the 0.4 development branch, see [automatic rational identities](#automatic-rational-identities) and [real predicates](#higher-degree-real-predicates). For a variable named e, use `2*e` to distinguish the product from scientific notation. Shortcuts for roots and π are specified below. Nested powers need parentheses. Unary minus binds outside powers. For rational polynomials, division requires a normalized nonzero constant denominator. A zero denominator yields inconclusive. In the published v0.3.0 default grammar, a standalone fraction with a denominator depending on `x` requires review. Powers use polynomial-ring semantics, including the empty product p^0 = 1. Every operand must be defined before an operation can simplify it. The display and text fraction commands \dfrac and \tfrac have the same meaning as \frac. Accepted TeX operator aliases are \cdot, \times, \le, \leq, \ge, \geq, \ne and \neq. Unicode ≤, ≥, ≠, × and − are aliases. The verifier also reads the inclusive signs ⩽ and ⩾ and the TeX commands \leqslant and \geqslant. Each includes equality at the endpoint.

Two rational polynomials are equivalent exactly when their reduced coefficient vectors are equal. This is sufficient by evaluation and necessary because a nonzero polynomial over the reals has finitely many roots. Comparing a scalar with a predicate is inconclusive. The scalar polynomial rule is distinct from the explicitly supported function, collection and interval rules below.

An integer exponent may carry a sign. Its magnitude fits an unsigned 32-bit integer. For a negative exponent the grader takes the exact reciprocal of the normalized base and raises it to the positive magnitude. The existing division rules determine whether that reciprocal can be represented. Zero gives a division-by-zero result. For a nonconstant polynomial denominator the [automatic rational identity rules](#automatic-rational-identities) preserve every excluded input. This accepts a written power of ten such as `6.12 × 10^(−2)` or `6.12\times10^{-2}`. The leading minus in `-2^-2` applies after exponentiation. A signed zero exponent follows the existing zero-power rule.

A relation chain is the conjunction of adjacent comparisons. VeriMath supports links with constant, linear or quadratic polynomial differences over rational coefficients, including irrational roots and quadratics with no real roots. Comparisons use the whole real solution set. For example, `2x^2-x-1<=0` and `x in [-1/2,1]` are equivalent. Omitting the left endpoint gives a counterexample at −½. For a positive nonsquare discriminant, the solver keeps both roots as exact quadratic irrational numbers. For example, `x^2<=2` and `x in [-sqrt(2),sqrt(2)]` agree. If two solution sets differ only at an irrational point, inspection returns a mismatch and the optional rational counterexample is absent. Multiplicity affects the signs on either side of a root. A solution-set rubric counts each included point once. Tasks that require a particular written equation or root multiplicities need a separate rubric. [Examples, independent checks and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/quadratic-relations.md)

## Higher-degree real predicates

On `development/v0.4`, the verifier can decide a univariate polynomial comparison when it certifies all real roots and their multiplicities. For example, `(x-1)^2*(x+2)>0` agrees with `(-2,1) ∪ (1,inf)`, and `x^4-5*x^2+6<=0` agrees with `[-sqrt(3),-sqrt(2)] ∪ [sqrt(2),sqrt(3)]`. A nonzero polynomial without real roots has the sign of its leading coefficient everywhere.

The solver removes powers of x and repeated factors using exact polynomial arithmetic, certifies the absence of real roots by signs of even-power terms or by Sturm's theorem, and can lift rational roots of a polynomial in x². A bounded search tests rational-root candidates and integer quadratic factors. Each candidate factor must divide the residual exactly. The solver must account for all real roots of the remaining factors as well. Failed or truncated searches do not establish root absence. Every recorded root must be rational or a supported quadratic irrational. An endpoint such as the real cube root of 2 cannot be displayed by this solver. [Some equation pairs](#real-equations-without-explicit-endpoints) can still be compared directly. The configured degree, coefficient, work and time limits apply to all proof operations. For each residual the candidate search checks ±1, up to 512 additional rational candidates and up to 512 quadratic candidates. The divisor search makes at most 512 trials per integer.

For a candidate integer factor `q(x) = a*x^2 + b*x + c`, the solver checks divisibility at `0`, `1` and `-1` and uses the leading coefficient of the primitive integer polynomial to restrict `a`. When the complete list of possible leading coefficients is smaller, `q(-1) = 2*(a+c)-q(1)` narrows the search within the same budget. For example, `(3*x^2-x-8)*(x^4+2*x^2+5)<=0` has exactly the solutions of `3*x^2-x-8<=0`. The fourth-degree factor is strictly positive everywhere.

For a fourth-degree residual with small integer coefficients, the solver also tests at most 128 ways to match the leading and constant coefficients of two quadratics, reusing the rational-root candidate lists. The cubic and linear coefficients determine a pair of linear equations. When those are dependent, the middle coefficient supplies a quadratic equation. Only an exact polynomial division with zero remainder certifies a split. For example, `2x^4-28x^3+149x^2-362x+341<0` agrees with `2x^2-16x+31<0` because the other factor is `(x-3)^2+2`.

**Rational real predicates on the 0.4 development branch.** Under the `auto` or `interval` rubric, a relation between supported rational expressions in the declared variable has a solution set over the real numbers. The grammar permits variable denominators, TeX fractions and negative integer powers. The verifier forms the reduced difference N/D and retains an exclusion polynomial G for the zeros of every original divisor, including holes erased by cancellation. A point belongs to a link's solution only when D and G are nonzero there and the sign of N times the sign of D satisfies the comparison. All six comparison operators use this rule, including `!=`. Conjunction intersects the admitted points of its adjacent links.

For example, `1/x=x` agrees with `[-1,-1] ∪ [1,1]`, `x/x=1` agrees with `x!=0`, and `(x^2-1)/(x-1)>=0` agrees with `[-1,1) ∪ (1,inf)`. Multiplication by zero, reciprocation and raising a rational expression to the zeroth power preserve its exclusions. A denominator that is identically zero requires review. Every real root of the reduced numerator, denominator and exclusion polynomial must be accounted for with the supported exact endpoint forms. For example, a comparison with `1/(x^3-2)` still requires review. Use the separate `rational_function` rubric to compare standalone rational functions by values and domains.

### Real equations without explicit endpoints

On `development/v0.4`, two real polynomial equations can have the same solutions even when VeriMath cannot write those solutions as interval endpoints. For example, multiplying `x^3-2` by `x^2+1` introduces no real roots. Squaring the first factor changes its multiplicity but keeps the same real solution. Use this comparison for solution sets. Questions that require the lowest possible degree or a prescribed multiplicity need a separate rubric.

```python
from verimath import Verifier

grade = Verifier(answer_type="interval")
assert grade.verify("x^3=2", "(x^3-2)^2*(x^2+1)=0").equivalent is True
assert grade.verify("x^3=2", "(x^3-2)*(x^2-3)^2=0").equivalent is False
assert grade.verify("x^3!=2", "(x^3-2)^2!=0").equivalent is True
assert grade.verify("x^3=2", "(x^3-2)/x=0").equivalent is None
```

When both ordinary endpoint proofs are incomplete, the verifier takes the square-free part of each nonzero difference between the two sides, removes their greatest common divisor, and uses Sturm's theorem to check the remaining factors for real roots. Any such root belongs to exactly one original zero set. For two `!=` comparisons, the same test compares their excluded points. An equation has finitely many real solutions and cannot equal the complement of another finite set.

This proof requires two standalone, single-line `=` or `!=` comparisons in the same real variable under `auto` or `interval`. Both must use polynomial arithmetic with rational coefficients. A completion can include a neutral final-answer heading. Variable denominators, function calls, chains and explicit intervals still require their own endpoint proofs. You can prepare a standalone equation even when its endpoints are unavailable. Comparing it with an interval still reports the unsupported endpoint and its source position. The proof shares the ordinary work and coefficient limits and reports no numerical witness.

### Real inequalities without explicit endpoints

Two inequalities can agree on every open interval and disagree at a single root. For example, multiplying by `(x-1)^2` adds a zero where `x^3>2` is already false. A factor of `(x-2)^2` removes the valid solution `x=2`.

```python
from verimath import Verifier

grade = Verifier(answer_type="interval")
assert grade.verify("x^3>2", "(x^3-2)*(x-1)^2>0").equivalent is True
assert grade.verify("x^3>2", "(x^3-2)*(x-2)^2>0").equivalent is False
assert grade.verify("x^3>2", "x^3>=2").equivalent is False
assert grade.verify("x^3=2", "(x^3-2)^2<=0").equivalent is True
assert grade.verify("x^3>2", "(x^3-2)*x/x>0").equivalent is None
```

On `development/v0.4`, this comparison applies when each inequality has at least one unresolved endpoint. The standalone and resource limits above still apply. Use `answer_type="interval"` to compare an equation or exclusion with an inequality in this case. Automatic grading leaves that combination for review. A predicate paired with an explicit interval still needs a complete endpoint proof.

The verifier compares signs at positive infinity and checks whether shared zeros are included on both sides. It divides both polynomials by their monic greatest common divisor. An odd-multiplicity real root in either remaining factor forces disagreement on an open interval. At each unshared even-multiplicity root, the sign of the common divisor determines the other predicate's truth. A [Sturm–Tarski query](https://isa-afp.org/browser_info/current/AFP/Sturm_Tarski/Sturm_Tarski.html) checks those signs exactly, without rounding the roots or constructing the product of the two original polynomials.

### Logical combinations of real comparisons

On `development/v0.4`, join complete real comparisons with `∧` (both must hold) or `∨` (at least one must hold). The TeX spellings `\land`, `\wedge`, `\lor` and `\vee` work too. Parenthesize groups that mix the two operations.

```python
from verimath import Verifier

grade = Verifier()
assert grade.verify("x^2=4", r"x=-2\lor x=2").equivalent is True
assert grade.verify("x=x", "x<0 ∨ x>0").equivalent is False
assert grade.verify("x=x", "x=x ∨ 1/x>0").equivalent is None

sets = Verifier(answer_type="interval", variable="t")
assert sets.verify("[0,0] ∪ (2,3)", "(t=0 ∨ t>2) ∧ t<3").equivalent is True
```

Each clause must name the same variable and may contain a chain such as `0<x<=2`. The verifier checks membership at the endpoints as well as between them. The second example differs only at zero.

Use polynomial comparisons, supported absolute values of polynomials and exact constant bounds. Each clause must be defined on the whole real line under the polynomial convention that `p^0` is the constant one, including at a zero of `p`. A nonconstant polynomial denominator, a square root with a variable radicand, or an undefined operation requires review even if another clause already covers the entire real line. The separate rules for [individual rational comparisons](#higher-degree-real-predicates) still apply outside logical formulas.

Keep the formula on one line. In a completion, use a standalone expression or a neutral final answer heading. Prose alternatives and multiple answer boxes do not establish a logical operation. Syntax and work limits apply to the entire formula.

### Absolute values in real predicates

Write |P| or use the matching TeX delimiters `\lvert … \rvert` and `\left| … \right|`. A constant absolute value reduces to a rational scalar. In a predicate, a variable magnitude must be a whole operand of a comparison. The default verifier also supports [standalone identities](#signed-square-roots-and-absolute-values) on `development/v0.4`.

The released engine supports affine arguments and signed affine bounds. It can compare an affine expression or its absolute value with a constant of the form a + b√d, for rational a, b and positive rational d. Chains such as `1-sqrt(2)<2x<=sqrt(3)` are supported. A sum with two independent radicals, a π term or a remaining cube or fourth root falls outside this boundary representation. [Quadratic boundary examples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/quadratic-boundaries.md)

The v0.4 development branch also supports rational-coefficient polynomials and rational functions when the necessary real roots can be certified.

- `|x^2-1|<1` agrees with `(-sqrt(2),0) ∪ (0,sqrt(2))`.
- `|x^2-4|<=|x^2-1|` agrees with `(-inf,-sqrt(5/2)] ∪ [sqrt(5/2),inf)`.
- `|1/x|>1` agrees with `(-1,0) ∪ (0,1)`.
- `|(x^2-1)/(x-1)|<=2` agrees with `[-3,1)`. Cancellation leaves the exclusion at x = 1 intact.

For A = N/D and B = M/E, the sign of |A| − |B| equals the sign of (NE − MD)(NE + MD) wherever both original expressions are defined. Multiplying the magnitude difference by the sum of the magnitudes preserves the sign, including when both vanish. If B is a signed operand, |A| − B is positive when B is negative. Otherwise the same product rule applies. Each factor is checked separately. The verifier tracks both original domains, repeated roots and endpoint inclusion without squaring the polynomials.

The existing degree, coefficient, work and endpoint limits apply. An unrepresentable root in a necessary factor requires review. Some signs can be proved without its roots, for example when an absolute value exceeds a strictly negative bound everywhere. A rational function inside an absolute value compared with an irrational constant requires review.

### Principal square roots in real predicates

On `development/v0.4`, a whole side of an equation, inequality or chain can be the principal square root of a univariate polynomial or rational function. Use `sqrt(x)`, `\sqrt{x}` or `x^(1/2)`. The solution set contains only inputs where every radicand is defined and nonnegative. This applies to `!=` as well. Canceled factors still exclude their zeros.

| Predicate | Solution | Reason |
| --- | --- | --- |
| `sqrt(x+2)=x` | `x=2` | The other root of the squared equation is −1, which has the wrong sign. |
| `sqrt(x)<=sqrt(4-x)` | `[0,2]` | Both radicands must be nonnegative. |
| `sqrt(x^2)=x` | `x>=0` | The principal root is the absolute value of x. |
| `sqrt(x/x)!=2` | `x!=0` | The radicand has a hole at zero. |

Try the comparison in either order. Squaring both sides without checking the sign would add an extraneous solution in the second assertion.

```python
from verimath import Verifier

real = Verifier(answer_type="interval")
assert real.verify("x=2", "sqrt(x+2)=x").equivalent is True
assert real.verify("x^2=x+2", "sqrt(x+2)=x").equivalent is False
assert real.verify("sqrt(x*(x-1)/(x-1))<=2", "[0,1) ∪ (1,4]").equivalent is True
assert real.verify("x=1", "sqrt(x)+1=2").equivalent is None
```

A leading minus sign changes the order of comparison. For instance, `-sqrt(x) >= -2` holds on `[0,4]`. Two roots with opposite signs can agree only when both vanish. An affine radicand also permits an exact quadratic boundary such as `sqrt(x)=1+sqrt(2)`, whose solution is `x=3+2*sqrt(2)`.

The verifier compares two real roots by ordering their radicands. Against a signed expression, it checks the sign of the other side before comparing squares. Every sign change and excluded input must be certified under the same polynomial limits. Sums of variable roots, nested variable roots and general radical function identities require review.

### Signed square roots and absolute values

On `development/v0.4`, the default verifier can confirm a standalone identity between two principal square roots, two absolute values or one of each. Each argument must reduce to a nonconstant polynomial in the configured real variable with rational coefficients.

```python
from verimath import Verifier

grade = Verifier()
assert grade.verify("-2*sqrt(x-1)", "-sqrt(4*x-4)").equivalent is True
assert grade.verify("sqrt(x^2-6*x+9)", "abs(x-3)").equivalent is True
assert grade.verify("(x+1)^(3/2)", "sqrt((x+1)^3)").equivalent is True
assert grade.verify("sqrt(x^2)", "x").equivalent is None
assert grade.verify("sqrt(-x^2-1)", "sqrt(-x^2-1)").equivalent is None
```

A nonzero rational factor can multiply the root or divide it. The verifier keeps its sign and absorbs the squared factor into the radicand. Positive odd powers preserve the input domain. For example, both sides of the third identity are defined exactly when x ≥ −1.

Equal signed squares prove the identity once the common real domain is known to contain a point. For a polynomial radicand, the verifier tests zero and the signs at infinity first. If needed, it checks for real roots of the square-free polynomial using Sturm's theorem. This also handles isolated inputs such as the real cube root of 2 for `sqrt(-(x^3-2)^2)`. An absolute value is defined on the entire real line.

The rule only confirms identities. Different signs, unequal squares and empty domains all require review. In particular, opposite signs can agree where the only permitted input makes the root zero. A product of variable roots, a variable denominator, a possibly undefined zeroth power or a zero multiplier also requires review. The usual degree, coefficient and work limits apply throughout.

Use a single expression on one line. Completion and final-line modes accept a standalone answer or a neutral answer heading. An earlier visible derivation or domain restriction requires review. Use a [real predicate](#principal-square-roots-in-real-predicates) to compare solution sets instead.

### Solution set representation

To identify a solution set, record membership on the leftmost open interval, then at and immediately to the right of each boundary, in order. Discard a boundary when membership is identical on its left, at the point and on its right. This representation is unique for finite unions of intervals and isolated points. Two chains are equivalent exactly when their records are equal, including whether each endpoint belongs to the solution.

## Factored polynomials

The verifier accepts matched TeX-sized parentheses wherever a scalar group can appear. For example, `\left(\frac{13}{2}\right)^2` equals `169/4`, and `\left(x-1\right)(x+1)` equals `x^2-1`. Each group closes with its own delimiter pair. The size commands count toward the token and work budgets, and a diagnostic points into the original answer. Tuple and interval rubrics retain their delimiter rules.

Keep adjacent factors on the same line when using implicit multiplication. For example, `2x` and `2\sqrt{4}` are products. A line break between the coefficient and the second factor can separate answers. In the v0.4 development version, use `*` or `\cdot` to continue a scalar product across lines. A TeX spacing command does not erase a line break. This restriction concerns the join between factors. A parenthesized factor can still contain more than one line.

The verifier accepts a signed numeric literal or parenthesized factor followed by a parenthesized factor. In the polynomial grammar, at least one of the two factors must contain the declared variable. The [grouped constants](#grouped-constants-and-powered-roots) rule covers a separate set of numeric products. Thus `3(x-2)^2` means `3*(x-2)^2`, and `(t-1)(t+1)` equals `t^2-1` when the question declares `t`. An ordinary space or tab may separate the factors. A line break or an earlier division slash at the same product level requires an explicit multiplication sign.

Write `x*(x+1)` for a variable followed by parentheses and `0.1*6` for a product of two numbers. Spellings such as `0.1(6)` can express a recurring decimal or measurement uncertainty. The parser leaves these ungraded. Polynomial expansion uses the existing degree, coefficient and work limits. A match certifies equal values for every real assignment. A question that requires a particular factored form also needs a separate check on the submitted form.

## Extraction

Strict mode accepts a complete raw answer, an entire math-delimited answer, or an entire boxed answer, optionally inside the delimiters. Accepted delimiter pairs are single dollars, double dollars, \( … \) and \[ … \]. A single sentence period inside math delimiters after a closing brace or parenthesis is accepted.

Completion mode recognizes a leading `<think>…</think>` block and reads the final text following it. An unfinished leading block is inconclusive. The final text may be a strict answer, an explicitly declared answer on the last line, or prose containing one terminal box. A declaration or Markdown answer heading can also introduce the value on the following line. Multiple boxes normally require review. For declared named fields, VeriMath v0.2.0 also supports individually boxed values, as described below. The suffix after the box may contain whitespace, one closing math delimiter and a sentence period. With a closing delimiter, the box must fill the math span. A recognized arithmetic or comparison operator directly before the box or its opening delimiter makes the answer inconclusive. For example, `Final: $2 \times \boxed{3}$.` abstains, while `Final: $\boxed{2 \times 3}$.` evaluates to 6. A trailing operation fails parsing. The extractor abstains on a prior answer declaration and on recognized English phrases that introduce the boxed value as rejected, uncertain, approximate or a bound. On the development branch, an introduction such as `I guess it is \boxed{2}` sends the response to review even when the number agrees with the reference. A completed sentence can separate an earlier guess from a new explicit answer. This heuristic relies on the producer using a terminal box to submit an answer. Arbitrarily worded or non-English prose can still be misread.

On the development branch, keep restrictions in the submitted expression. An earlier visible statement such as `For x ≠ 0.` can change a polynomial's domain even when a separate final line gives just `x+1`. The same applies to statements such as `Assume that x > 0`, `x is positive` or `x ∈ (0, 1)`, even across an intervening calculation. A numerical check such as `For x=2 we get 3` alone does not narrow the domain. The same safeguard applies to explicit multivariate and rational functions and to restricted periodic families. Text inside a complete leading `<think>…</think>` block is excluded from this check. For exact domain comparison use `answer_type="rational_function"` and write `x+1, x!=0` inside the answer.

In completion mode, write `\boxed{…}` with the opening brace next to the command. A visible `\boxed {…}`, `\fbox` or `\framebox` can contain another answer and sends the submission to review, even before a standard box.

**Restated answers.** A complete declaration of a number or a declared choice can be followed on a new line by one exact copy in a box. For example, the following submits 12.

```text
The final answer is \(\boxed{12}\).

**Final Answer**
\boxed{12}
```

The copy must stand alone, optionally with an answer heading or display delimiters. Different values, separate part labels, two unlabelled boxes, operations between boxes and a third box require review. This rule checks the repeated text before comparing with the reference. It does not collapse two independently requested components that happen to have equal values.

On the 0.4 development branch, signed decimals, simple TeX fractions and rational multiples of π or a single square root can also be restated. The two boxes must use the same spelling. For example, writing `2\sqrt{3}` and then `\sqrt{12}` requires review, even though they are mathematically equal.

On the 0.4 development branch, completion mode can also recognize an empty box in a first-line formatting instruction. For example, the following submission gives the sum as 12.

```text
Write your final answer in \boxed{}.
The sum is \boxed{12}.
```

The instruction must use a literal empty box on its own line of prose. Automatic scalar grading requires a single later box containing one of the numerical forms above and an explicit answer or quantity heading. An example with a filled box, earlier competing claims, an operation on the submitted box or another box still requires review. Both the history checks and byte offsets use the original submission.

A numbered fill-in question can immediately follow the formatting instruction. For example, in “3. If `\(x=4\)`, then the value of `\(2x\)` is `\(\qquad\)`” the condition belongs to the question. A condition on the submitted result, a filled-in value or a second subproblem still prevents a decision.

Since v0.1.1, the spacing commands `\,`, `\:`, `\;` and `\!` before a terminal box or its opening delimiter preserve the preceding mathematical context. In `2 \cdot\, \boxed{3}` the box marks only the second factor, so completion mode abstains. The same rule applies to a middle dot or fraction slash before the box. [Controls and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/extraction.md#when-a-box-marks-only-one-factor)

Bold Markdown headings support `**Answer:**`, `**Final answer:**` and `**Correct answer:**`, case-insensitively. The colon can appear inside or directly after the bold text. A heading can also end without a colon. Put a single answer after the heading or on the next nonempty line. A box on the heading line must occupy the answer payload. An earlier filled heading counts as a declaration, including when the next declaration uses plain text. [Labelled cases and coverage](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/markdown-answers.md)

Completion mode also recognizes a line beginning with one to six hash marks, a space or tab, and the heading `Answer`, `Final Answer` or `Correct Answer`. Up to three leading spaces, bold heading text, and space-separated closing hashes are allowed. Use a colon for an inline value under a plain hash heading, or place the value on the next nonempty line. A declaration can introduce a multiline display with paired `\[…\]`, `\(...\)` or `$$…$$` delimiters on their own lines. An unfinished backtick or tilde code fence in the final text abstains.

On the 0.4 development branch, a formatted claim after “thus,” “hence,” “therefore,” or “so,” also counts as a prior answer. For instance, `Thus, **Answer**: 2.` followed by `Final answer: \boxed{3}` requires review. This history check does not make an inline heading sufficient to submit an answer.

A completed line after a heading counts as answer content when the verifier encounters a later box. A lead such as “The probability is” immediately before the box can introduce the same answer. A section containing a table and then a separate boxed expectation abstains. This policy also abstains when a completed answer is repeated in a separate box. [Examples and field results](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/answer-headings.md)

With declared choices, a single boxed option can follow a completed mathematical result and its own answer sentence. For example, `We obtain \(n=2\). The answer is \boxed{C}.` submits C. The question determines whether C is correct. [Examples and measured coverage](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/computed-choices.md)

**Explicit choice conclusions.** With `choices="ABCD"` and completion mode, `Both methods agree. Therefore, the correct answer is \(\boxed{C}\).` selects C. The verifier compares that selection with the key. It does not check whether the reasoning implies C or the key solves the original problem. This rule requires a separate explicit answer clause. Earlier option labels, competing selections and recognized conditional or hypothetical introductions block it. A sentence such as `The value of x is \(\boxed{C}\).` alone does not establish a choice.

The 0.4 development branch also recognizes explicit selections such as `**Conclusion:** The correct answer is \boxed{B}.` and `After checking all options, the correct answer is \boxed{C}.` The heading alone cannot settle conflicting choices. For a numerical key and a submission written as a letter, see [exact option mapping in the OpenR1 importer](openr1.md#match-a-numeric-key-to-an-option).

An option can also be identified directly, as in `The range of \(x\) is given by option \boxed{B}.` or `Checking the options, the correct answer is \boxed{B}.` These forms require an unqualified selection with no conflicting earlier claim. The verifier compares the submitted letter with the key. It cannot check the content of option B from its label.

With declared choices in completion mode, the final line can explicitly select an option. Examples include `I choose option B.`, `Our final pick is C.` and `The only correct choice is A.` The whole label must be present. This form may follow a calculation or a brief statement confirming the computation. Other prose, earlier competing labels, instructions to disregard the answer, conditional claims and examples require review. A bare `I choose B` can refer to a mathematical object.

For a conclusion about the true or false statement, the complete-option-review route accepts explicitly named row headings such as `Option A.`, `Statement (B)` and `**Proposition C.**` followed by their row contents. A judgment can be written as `This statement is **true**.` or `Verdict: _false_.`, or directly as `Option (D) is **true**.` A frame such as `After checking all options, the false statement is \boxed{B}.` requires the complete review. Every declared label must have exactly one unconditional judgment and exactly one must match the terminal criterion and label. A named row's punctuation, emphasis or framing cannot supply a missing judgment or override a competing selection. Bare row markers such as `A.` and `(B)` require an explicit opening line of `Let's analyze each option:` or `Let's evaluate each option:`. Otherwise a letter may denote a mathematical step.

On the 0.4 development branch, the calculation before an explicit choice may name a point such as `\(A(1,3)\)` or a discriminant such as `\(D\)`. Each potential label needs a clear role. For example, `We start at point \(A\).` can precede `The distance is 5. The answer is \boxed{C}.` on a new line. An earlier selection or a standalone `\(A\)` still sends this form to review.

**Computed quantities in choice questions.** Consider a question with the declared labels A through D. This completion selects C.

~~~text
\[x = 2 + 3 = 5\]
Thus, the value of \(x\) is \(\boxed{C}\).
~~~

The preceding calculation must name the same quantity and end with a closed numerical result. Its role is to distinguish the letter from a symbolic value. The name can include a description such as “the product \(ab\)” or “the value of the real number \(x\)”. An earlier conflicting value for the product also requires review, even if it omits the symbol. A short chain such as `3x = 15 \implies x = 5` can also supply the calculation. A line beginning with “Next, we calculate” can introduce a step in the work. An instruction to ignore the next line still requires review. The verifier reads C from the submission. It neither looks up a label for 5 nor checks the reasoning that led to 5. Omitting the calculation, computing a different quantity, using C as a variable, giving an earlier competing value or qualifying the answer can all require review.

An earlier equation such as `\(3 + x = 9\)` assigns 9 to the entire expression. It can precede `\[x = 6\]`. An earlier `\(x = 9\)` conflicts with that calculation and requires review. A separate, complete `\(x = 6.0\)` repeats the result and can precede the calculation. For a single variable or a function at an integer argument, a previous negation or explicit product can corroborate the result. For example, `\(2 \cdot f(3) = 12\)` agrees with `\[f(3)=6\]`. This check requires a nonzero factor and exact rational arithmetic. A deduction such as `\[4x = 8 \implies x = 2\]` can also precede a repeated `x = 2`. A conflicting assignment inside the chain requires review. Grouping, TeX spacing or a reversed equality can conceal an earlier assignment. For example, `7 = (x)` can block a later `x = 6`. The verifier uses this broader spelling check only to flag ambiguity.

In a single display, `7a=14 \\ a=2` can support a choice about `a`. Each preceding linear equation must determine that same unique rational value. Changing `14` to `15` or inserting `b=3` requires review. This check accepts up to 16 rows in 512 bytes with up to eight signed integer terms per side and at most nine digits per coefficient. Repeated formulas for the same indexed term use the single-line reduction checks below.

Two given equations can introduce the work. For example, “We know the following conditions” can introduce two numbered equations on separate lines. An explicitly named system of two equations can use the LaTeX `cases` environment. Both equations must be complete, have distinct left sides and leave the requested quantity for the calculation. This rule identifies givens. It does not solve the system or accept a choice between conditional answers.

The history check also recognizes assignments such as “x is 9”, “x has value 9”, “\(x\) equals 9” and `x = 4 + 5 = 9`. For a single addition, subtraction, multiplication or division of two written decimal numbers in a calculation, the intermediate value must agree exactly with the last value. This check allows up to 18 digits across both operands. For example, `x = 1/2 = 0.5` can establish a result. The rounded step `x = 1/3 = 0.33` requires review. Phrases that withdraw or qualify the work, such as “skip this calculation” or “for comparison only”, also require review.

In the final calculation, the verifier also checks compound arithmetic that uses only numbers, grouped operations, fractions, square roots and π. For example, `x = 2(3 + 1) = 8` supports a declared choice, while `x = 2^3 = 5` requires review. A product such as `3[5+25]` can support a choice when the bracketed sum or difference is an exact integer. A list, a nonintegral subtotal or a bare bracketed number cannot establish the calculation. A grouped exponent can show a substitution such as `2^{(5+3)/4}`. An integer before a fraction can denote a product in this check only when the numerator is a formula and the factor evaluates to a rational number of at least one. Literal mixed numbers and decimals followed by parentheses remain ambiguous. A previous complete assignment to the same quantity, including a reversed equation like `2^3 = x`, must agree. The calculations share the submission’s resource limits. These rules apply only to the work preceding a choice. For standalone answers, use explicit multiplication between numeric factors except for the [supported grouped constants](#grouped-constants-and-powered-roots). An earlier value can conflict even in an aligned row, alongside a second equation or before a TeX equation number. For instance, `w=1, 37=x` prevents `x=5` from supporting a later boxed choice.

A prior `\(x\neq 5\)` conflicts with a later `x = 5` calculation. A conflict or an unsupported comparison between recognized literals requires review. This check covers a single bound on the named quantity in a math span. It cannot establish consistency of an entire derivation.

The calculation and conclusion may repeat a product like `xy`, a derivative value like `f'(2)`, or a logarithm like `\lg 100`. The two names must match. The verifier can read a choice after `f'(2)=4` without differentiating the function or treating `f(2)` as the same quantity. A tangent calculation can start with the quotient of sine and cosine of the same angle, provided the calculation ends with a numerical result.

A modulus, magnitude or absolute value needs a calculation with matching bars. For example, `\[|z|=5\]` can support “The modulus of `\(z\)` is `\(\boxed{A}\)`.” A calculation of `z` alone or a negative magnitude leaves the comparison in review. The same checks apply to “the value of `\(|z|\)`.” A fraction missing its denominator or an unmatched bar cannot establish this kind of selection.

Sequence conclusions can identify the calculated quantity by its index. For example, `\[a_3=7\]` followed by “Thus, the third term is `\(\boxed{B}\)`.” selects B. “The sum of the first three terms” needs a partial sum such as `S_3`. A different index, a conflicting earlier value or a mismatch between a term and a sum requires review.

A description can also refer back to an explicitly named symbol. For example, “Find the volume `\(V\)` of the cone.” and `\[V=4\pi\]` establish what “the volume of the cone” refers to. Switching the conclusion to the volume of a cylinder requires review. The symbol alone cannot tell the verifier which object the author meant.

Some words have a specific role in a calculation. For example, “The imaginary part must be zero” can introduce a numerical result. A complete statement like “Two vectors are perpendicular if their dot product is zero.” ends its own condition. An open condition like “If two vectors are perpendicular,” or a subproblem heading like “Part II” still requires review. A condition on a function definition can precede a separate request for a value, as in “The function is odd. When `\(x>0\)`, `\(f(x)=2x\)`. We need to find `\(f(-3)\)`.” The same argument and function must appear in the subsequent calculation and conclusion. Conditions on the choice still require review.

“Add the next coefficient” can introduce a calculation in synthetic division. A transition such as “leading to” can connect a closed math span to the final equation. Both forms still need a complete calculation of the quantity named in the choice sentence.

The calculation can repeat the same literal value while reducing a fraction. For example, `x = \frac{12}{-18} = -\frac{2}{3}` gives one value. A sign mismatch, a literal zero denominator or a rounded equality such as `x = \frac{1}{3} = 0.333` requires review. The check uses exact cross multiplication with up to 18 digits per integer or decimal, or per numerator and denominator.

The result can also be a rational multiple of π or a single square root, such as `\frac{\pi}{2}` or `-2\sqrt{3}`. These forms use positive integers of at most nine digits for the radicand, coefficient magnitude and denominator. The signs must agree before the verifier compares squared magnitudes. A sign change, an ambiguous ± or a comparison that exceeds the arithmetic bound requires review.

The verifier distinguishes the article in “A geometric sequence” from the choice A. An explicit choice can also follow work that introduces a mathematical name. For example, “the discriminant `\(D\)`” can introduce `\[D=9-5=4\]`, and “points `\(A\)` and `\(B\)`” can introduce the coordinates of A. A bare letter, a request to use B, or a competing answer still requires review. For structured results, pass the selected label directly with the declared choice alphabet.

A final answer may put one sentence period between the closing box brace and its matching math delimiter. Completion mode accepts this spelling when the math span is the entire visible submission or has an explicit, unconditional answer heading. An extra digit, another sentence stop or a conflicting declaration sends the answer to review. [Source checks and rounding counterexamples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/display-period.md)

Final-line mode reserves a single ASCII case-insensitive `Final answer:` marker at the start of the last nonempty line, after trimming whitespace. It consumes the whole payload as a strict expression, optionally followed by a sentence period. One closed leading reasoning block is skipped. Earlier boxes are allowed. Missing, empty or repeated marker lines abstain. In both candidate modes, stray or nested reasoning tags are inconclusive. These two modes and strict mode read references as complete mathematical answers.

Final-line mode also checks whether a fenced code block is still open at the marker. A fence opens with at least three backticks or tildes after up to three spaces. A closer uses the same character at least as many times, followed only by whitespace. An unfinished fence makes the submission inconclusive and the diagnostic reports the original byte offset of the opener.

### Boxed arithmetic results

In the 0.4 development version, automatic completion mode can check a numeric equality that ends in a single box. The whole visible submission must be one calculation, optionally introduced by an answer heading. Every step must give the same exact value as the box before VeriMath compares it with the reference.

```python
from verimath import Verifier

grade = Verifier(completion=True)
answer = r"Final answer: \[3/6 = 0.5 = \boxed{\frac{1}{2}}\]"
assert grade.verify("1/2", answer).equivalent is True
assert grade.verify("1/3", answer).equivalent is False
assert grade.verify("1/2", r"$3/6 = 0.6 = \boxed{0.5}$").equivalent is None
```

A bare box on the next line can also confirm a complete display enclosed in `\[ … \]` or `$$ … $$`. The check allows up to eight expressions before the box. Each fits on one line and uses numbers with at most nine consecutive digits. The links, expressions and boxed value share the token and work limits. Use explicit arithmetic with exact numbers. Unknowns, unit suffixes, division by zero and `0^0` in a calculation require review. An equation such as `x+1=3` does not establish that the submitted answer is 3.

### Independent scalar results

On the v0.4 development branch, automatic completion grading checks independent numeric results before comparing the submitted value with a reference. A response containing just one or more scalar records followed by a final answer must agree throughout. A record can be a bare calculation, a math display or a declaration such as `Result: 5` or `The calculated result is 5`.

An adjacent instruction such as `Do not submit this.` still applies if a final heading follows it. In `I retract 9/3.` followed by `Final answer: \boxed{3}`, the values coincide and the response needs review. In `Reject x = 3.` followed by `Final answer: \boxed{0}`, the explicitly excluded value differs from the submitted one. The comparison uses the same token and work limits as the answer. If it cannot establish a difference, the verifier abstains. A conditional heading such as `If x > 0:` requires review. A complete case such as `When x = 2: 2 + 1 = 3` can precede an unconditional answer. These checks cover specific phrases in the adjacent statement. They do not infer intent from an entire derivation.

```python
from verimath import Verifier

grade = Verifier(completion=True)
answer = "\n" + r"Final answer: \boxed{2(\sqrt{4})}"
assert grade.verify("4", "Result: 2+2" + answer).equivalent is True
assert grade.verify("5", "Result: 2+2" + answer).equivalent is False
assert grade.verify("4", "The calculated result is 5." + answer).equivalent is None
assert grade.verify("5", r"\[5\]" + answer).equivalent is None
```

In a longer explanation, a separate numeric conclusion labelled `Result:` immediately before the answer can also require review. A standalone declaration such as `Final result: 3` or `**The final result is** 3` can trigger review even if more prose follows it. Numbered calculation steps and named quantities can refer to different subjects. For example, calculating a probability of 1/3 can lead to a final answer of 4 when the question asks for the sum of its numerator and denominator.

This check covers the default automatic scalar domain in completion mode. Each earlier numerical expression fits on one line and is limited to 512 bytes. At most eight expressions can corroborate the submitted scalar. They share the token and work limits. An unsupported comparison, a zero divisor or an undefined arithmetic step in a recognized record prevents a decision. The verifier does not infer the intent of arbitrary prose or validate every step of a proof.

### Quantities and explicit selections

On the v0.4 development branch, a period inside a math display can follow a boxed scalar after a heading such as `The sum is`. A physical heading can specify a measured object such as a segment, a shape or a moving vehicle. The submission must still state the unit. Length, area, volume and speed are nonnegative in these new forms. Velocity can be signed.

```python
from verimath import Verifier

scalar = Verifier(completion=True)
answer = "Thus, the sum is\n" + r"\[\boxed{7}.\]"
assert scalar.verify("7", r"\[2+5=7\]" + "\n" + answer).equivalent is True
assert scalar.verify("7", r"\[2+4=7\]" + "\n" + answer).equivalent is None

area = r"The lateral surface area of the cone is \boxed{3} square meters."
assert scalar.verify("30000 square centimeters", area).equivalent is True
assert scalar.verify("3", area).equivalent is None

choice = Verifier(choices="ABC", completion=True)
response = r"The possible values of \(x\) are 3 or 5. The answer is \boxed{B}."
assert choice.verify("B", response).equivalent is True
assert choice.verify("C", response).equivalent is False
assert choice.verify("B", response.replace("5.", "B.")).equivalent is None
```

Use these headings on their own or after **one complete arithmetic display**. The scalar headings cover a value, sum, product, total or result. An intermediate quantity such as `the value of the integral` still requires review. In the latter case VeriMath checks each step against the submitted amount before comparing it with the key. A label in the calculation must name the same quantity. Use the same unit in the calculation and the box. Extra context, qualifications or conflicting results can require review. Automatic measurement grading accepts a proven match and leaves a mismatch for review.

In a declared choice question, two finite alternatives can describe possible values of a mathematical expression. A negation can distinguish mathematical properties, such as an even function that is not odd. The response still needs an explicit selection. Preceding work must start with a mathematical premise and stay within a limited vocabulary for calculations. Competing labels, retractions and ambiguous framing can require review. This checks the selected label only. It does not choose between alternatives or prove the reasoning in the option text.

### Earlier symbolic calculations

On the v0.4 development branch, completion mode checks a separate display immediately before a submitted expression in inferred parameters. For example, when a response expands a square and then boxes the expansion, every term in that display must agree with the submission. VeriMath checks the response before comparing it with the reference.

```python
from verimath import Verifier

grade = Verifier(completion=True)
answer = "\nFinal answer: " + r"\boxed{a^2+2*a*b+b^2}"
right = r"\[(a+b)^2=(b+a)^2\]"
wrong = r"\[(a-b)^2=(a+b)^2\]"
assert grade.verify("(a+b)^2", right + answer).equivalent is True
assert grade.verify("(a+b)^2", wrong + answer).equivalent is None

# Cancelling t-1 would discard the exclusion at t = 1.
result = r"\[(t^2-1)/(t-1)\]" + "\nFinal answer: " + r"\boxed{t+1}"
assert grade.verify("t+1", result).equivalent is None
```

Use explicit multiplication between parameter names. An inferred variable followed by parentheses can look like a function call. A declared linear factorization has its own product grammar. Keep each term on one line. The display may span several lines and contain up to eight terms joined by equals signs, with at most 512 bytes inside the delimiters. Terms, equals signs and submitted expression share the token and work budgets.

A different parameter, a conflicting result or a possible change of domain requires review. The verifier also checks for restrictions in earlier work, including simple equations that could fix a parameter. In an intermediate calculation it can check a sum of positive integer exponents and a factorial rewrite phrased as `Given that \(6! = a\), write \(7!\) as \(7 × 6! = 7a\).`. These checks concern the submitted expression. They do not certify a proof or validate every line of prose.

### Checking a calculation before a choice

On the 0.4 development branch, the last line of a calculation can end in an exact expression such as `\sqrt{2}-1` or `3(1-3^{-8})`. In this form each equality must link expressions with the same exact value. The verifier uses that result to distinguish a choice letter from a variable. It still grades the submitted letter against the key.

```python
from verimath import Verifier

grader = Verifier(completion=True, choices="ABCD")
reply = r"""Given \(0 < x < 1\).
\[x=\sqrt{8}/2-1=\sqrt{2}-1\]
The value of \(x\) is \(\boxed{B}\)."""
assert grader.verify("B", reply).equivalent is True
assert grader.verify("C", reply).equivalent is False
assert grader.verify("B", reply.replace("0 < x", "1/2 < x")).equivalent is None
```

Both ends of a stated numeric bound must admit the submitted result. The verifier checks numeric links in the same chain and sends incomplete operands at the 512-byte scan limit to review. For a single letter, a bound can also apply to a rational-coefficient polynomial or its absolute value. For example, the expression above satisfies `x^2+2x <= 1` exactly. A strict inequality in its place requires review. When a bound contains a calculation such as `x < 2 * 3 = 6`, each equality must hold. The closing compound result allows at most nine consecutive digits in a number. All parsed steps and restrictions share the verification limits.

When the conclusion names a measurement, its range matters. A radius or volume cannot be negative. An ellipse requires `0 ≤ e < 1` and a hyperbola requires `e > 1`. Signed quantities such as a slope can be negative. These checks cover recognized statements about the same quantity. They do not establish the full derivation, infer option contents or solve arbitrary constraints from prose.

### Consistency of choice deductions

On `development/v0.4`, a choice can follow a calculation connected by `\implies`, `\Rightarrow` or `⇒`. The verifier checks supported equations at the value in the response. For example, substituting 3 into `x^2=9` confirms the calculation is consistent. Substituting 3 into `x^2=4` rules it out, even if a later display repeats `x=3`.

```python
from verimath import Verifier

grader = Verifier(completion=True, choices="ABC")
reply = r"""\[x^2=9 \implies x=3\]
The value of \(x\) is \boxed{B}."""
assert grader.verify("B", reply).equivalent is True
assert grader.verify("C", reply).equivalent is False
assert grader.verify("B", reply.replace("x^2=9", "x^2=4")).equivalent is None
```

The check uses exact arithmetic on the original operands, before cancellation. A denominator that vanishes at the submitted value, a square root of a negative number or an invalid logarithm leaves the choice in review. The limit is 16 steps in a 512-byte display. Steps that need the expression parser share the submission’s token and work budgets. A bounded integer calculation can also check an affine equation for a repeated subject such as `xy`.

For named measurements the work must link the symbol to the object. An explicit definition such as `The eccentricity \(e\) is given by \(e=c/a\)` can refer back to a single identified conic. Competing object labels or an unrelated symbol require review.

These checks grade the **selected letter**. They cannot establish that an equation has a unique solution or that every step of the reasoning is valid. Symbolic working in other variables can precede an independently checked step. It cannot supply the final numeric evidence by itself.

### Approximate declarations

A positive `abs_tol` enables the prefix `approximately` in a declared completion or final-line answer. For example, `Final answer: approximately 7.01` supplies the numerical expression `7.01`. Strict references still require a complete mathematical expression. Zero tolerance uses the exact declaration rules.

Completion mode also accepts `The result is approximately …` and corresponding declarations of an answer, value, sum or estimate. A value or sum may name a single inline math subject, the integral or the series. An optional accuracy clause can give an unsigned decimal or a braced TeX fraction. This clause describes the submission. Only the configured `abs_tol` sets the grading bound. The submitted magnitude follows `approximately` and can appear in a math span or a single box. The usual unit, ambiguity and resource checks apply.

In free-form completions, an approximate assertion can start the final text or follow a completed sentence or display. The preceding prose line must end in a period or exclamation mark and pass the qualifier checks. A standalone display closer also establishes a boundary. Pending answer headings lead into the assertion. A preceding conflicting declaration, question, rejection or guess can leave the response undecided. The final-line protocol uses its explicit terminal marker. [Executable examples](python.md#reading-an-approximate-submission)

### GSM8K numeric records

Select `extraction="gsm8k"` for GSM8K records. The final nonempty line of a submission starts with `####` or uppercase `A:`, followed by an ASCII space or tab and one signed or unsigned decimal. A reference accepts the same record format or a bare decimal. Digits are ASCII, a decimal point requires following digits, and comma-separated integer groups must have three digits after a leading group of one to three. For example, `+1,200.50` and `1200.5` denote the same exact rational.

Working before the marker may contain intermediate numbers. An earlier marker line of either spelling makes the record ambiguous. A missing marker or an unfinished code fence abstains. An optional closed leading reasoning block is skipped on submissions. A fraction, unit suffix, expression or trailing explanation in the numeric field fails parsing. Input size and numeric limits apply to the complete original record and parsed numeral respectively. Source offsets refer to the original UTF-8 bytes, including group separators. [GSM8K evaluation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/gsm8k.md)

## Exact exponential values

On the 0.4 development branch, automatic grading with the default variable recognizes powers of an integer base greater than one with index `n`. A grouped index can include an integer shift. One explicit multiplication or division by a positive integer and one signed integer offset may follow the power. For example, `2^{n-1}+3` agrees with `2^n/2+3`. The shift is evaluated exactly within the parser and arithmetic limits.

Only matching bases, rational scale factors and offsets establish equality. In `2^n-1` the subtraction is outside the power, so a comparison with `2^{n-1}` goes to review. A mismatch alone cannot rule out equality for a particular index. In completion mode use a standalone expression or a clear unconditional answer heading. A local assignment such as `n=4` or a competing result can leave the submission undecided.

Automatic grading accepts integer arguments to `exp` and `\exp`, and the Unicode exponential constant `ⅇ`. For example, `exp(-2)` agrees with `1/ⅇ^2`. Rational expressions in this constant have exact values. Division by an identically zero expression stays in review. The standard degree, coefficient, token and work limits apply.

A plain undeclared `e` can also stand for a question-specific quantity such as eccentricity. With the default variable, `e*e` agrees with `e^2` for every scalar value of that symbol. Comparing either with `exp(2)` stays in review. In a visible derivation, a separately stated assignment must repeat the submitted power. A local binding of e or a denominator involving e sends the answer to review. A declared variable `e` uses its configured algebraic domain. [Supported forms, extraction and source checks](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/exponential-values.md)

### Positive rational bases

On `development/v0.4`, the default real variable and explicitly declared real variables support powers of positive rationals with rational polynomial exponents. Group compound exponents in braces or parentheses. An ungrouped exponent binds a single, optionally signed variable.

| Compare | With | Result |
| --- | --- | --- |
| `4^x` | `2^(2*x)` | Equivalent |
| `(2/3)^x * (3/5)^x` | `(2/5)^x` | Equivalent |
| `4^(x+1/2)` | `2*4^x` | Equivalent |
| `(2^x+3^x)^2` | `4^x + 2*6^x + 9^x` | Equivalent |
| `2^x` | `3^x` | Review by default. Different with `variables="x"` |
| `2^(x+1/2)` | `sqrt(2)*2^x` | Review because the coefficient is irrational |
| `(2^x-1)/(2^x-1)` | `1` | Review because the quotient is undefined at zero |

A computed base must be a positive constant on the entire domain. With `variables="x,y"`, `(2*(x^2+1)/(x^2+1))^y` agrees with `2^y`. The similar expression `(2*x/x)^y` requires review because the base is undefined at zero.

On the 0.4 development branch, `subs` replaces variables in both the polynomial coefficient and the exponent. The same [whole-domain checks](#simultaneous-substitution) apply to every replacement. A shift of one half contributes a factor of 2 for base 4. For base 2 it would introduce an irrational factor and requires review.

```python
from verimath import Verifier

v = Verifier(variables="x,y")
assert v.verify("2*4^y", "subs(4^x,x,y+1/2)").equivalent is True
assert v.verify("4^y", "subs(4^x,x,y+1/2)").equivalent is False
assert v.verify("2^y", "subs(2^x,x,y+1/2)").equivalent is None
assert v.verify("2^(x+1)", "subs(2^x,x,(x^2-1)/(x-1))").equivalent is None
```

The verifier factors each reduced base and collects a polynomial exponent for each prime. Constant powers of primes must combine into a rational coefficient. Addition collects matching exponent lists. Products add exponents. Division requires a single exponential multiplied by a nonzero rational constant. Nonnegative integer powers use repeated squaring. As for polynomials, a zeroth power gives the empty product only after the base has been verified to be defined everywhere.

A difference between two normalized sums proves that the functions differ on the full declared real domain. Unique factorization makes the logarithms of distinct primes linearly independent over the rationals. Along a generic ray the distinct nonconstant exponent polynomials eventually have a strict order. The largest exponential then dominates the other terms, even with polynomial coefficients. This argument does not assume different functions disagree at every point.

The reduced numerator and denominator of each base must fit in 32 bits. Factoring uses the normal work budget. Each constant prime exponent has a 32-bit magnitude bound, and coefficient powers must fit the bit budget. A sum permits at most 128 distinct exponential factors, 32 primes per factor and 4,096 combined entries for the terms, prime indices and polynomial monomials. The usual degree, term, token, depth and work limits apply.

Nonpositive and variable bases with variable exponents, excluded inputs, mixed trigonometric or logarithmic expressions, derivatives and equations involving these sums require review. Plain `e` and indexed sequence rules keep their existing meanings.

### Indexed sequences on the 0.4 development branch

Use a literal index `n` and a sequence name from `a`, `b`, `c`, `u`, `v`, `S` or `T` with the default automatic domain. `S_n=n(n+1)/2` agrees with `S_{n}=(n^2+n)/2`. The parser treats adjacency between the index and a parenthesized factor as multiplication in a sequence rule. A nonzero constant difference between two polynomial rules for the same sequence proves disagreement at every index. Other polynomial differences require review.

The shifted powers above also support a positive integer multiplier before the base in a named sequence. For example, `a_n=6*3^{n-1}` agrees with `a_{n}=2*3^n`. Different geometric rules stay in review. In completion mode, the submission must supply the name, either in the formula or in a heading such as `The formula for \(S_n\) is \boxed{(n^2+n)/2}.` A different output name, a shifted left-hand index, a recurrence or a case restriction does not establish the same rule. These comparisons do not prove that a rule solves a recurrence.

## Binary answers

In v0.2.0, an explicit yes/no answer compares with another yes/no answer. True and false form a separate answer family. Both accept a plain word or a single TeX text span. For example, `Yes` and `\text{yes}` agree. A comparison of `Yes` and `True` stays in review. [Completion framing and mathematical checks](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/binary-answers.md)

## Cartesian line equations

Automatic grading with the x variable can also compare complete affine equations with y as the output. For example, `y=2*(x-1)` and `y=2x-2` agree. Parallel equations with different intercepts disagree at every input. Lines with different slopes can intersect, so they remain in review without more information about the question's domain. [Line-specific extraction and source-question checks](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/cartesian-lines.md)

**Polynomial graphs.** In the same automatic mode, two complete equations `y=p(x)` with rational polynomial right-hand sides can be compared by coefficients. For example, `y=(x+1)^2` agrees with `y=x^2+2x+1`. A nonzero constant vertical shift proves disagreement at every input. Other unequal coefficient patterns require review because the graphs may intersect. A variable denominator, a restricted branch or a line heading on a quadratic also requires review. This rule does not turn an arbitrary implicit relation into a function.

On `development/v0.4`, [automatic Cartesian comparison](#polynomial-equations) also recognizes proportional implicit equations.

A single preceding display can confirm the boxed graph. Both polynomial rules must parse within a shared work and token budget and agree exactly. For example, `\[y=x*x\]` on one line followed by `The equation of the parabola is \boxed{y=x^2}.` confirms the same graph. Several different equations in the derivation can still prevent extraction.

## Polynomial function definitions

Automatic grading compares explicit single-argument polynomial rules for the same named function. For example, `f(x)=(x-1)^2` equals `f(t)=t^2-2t+1`. A constant nonzero difference separates two rules for every possible input. Other differences can depend on the question's domain and go to review. Submit a standalone rule or use a supported final-answer heading. [Grammar, extraction and examples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/polynomial-definitions.md)

On the v0.4 development branch, a standalone definition of `f`, `g` or `h` can also contain a rational function of one bound input. Both sides must name the same function. A change of input letter is harmless. The verifier checks the reduced formula and every excluded real input, including holes introduced by intermediate divisions. Optional comma- or semicolon-separated `!=` clauses restrict that same input. Write positive integer powers and use division for reciprocals.

| Reference | Submission | Result |
| --- | --- | --- |
| `f(x)=(x+1)/(x-1)` | `f(t)=1+2/(t-1)` | Equivalent |
| `g(x)=(x^2-1)/(x-1)` | `g(u)=u+1, u!=1` | Equivalent |
| `g(x)=(x^2-1)/(x-1)` | `g(u)=u+1` | Review |
| `h(x)=x+1` | `h(t)=(t+1)*(t^2+1)/(t^2+1)` | Equivalent |

A mismatch involving a rational rule goes to review because the question might restrict the inputs. For a definitive comparison on the natural real domains, use `answer_type="rational_function"` with the two bodies written in the same variable. A bare formula, a value at one point, a different function name or an unsupported condition cannot establish a matching definition.

## Resource limits

Each reference preparation and each candidate evaluation has an independent work counter and cooperative deadline. Input scans, token/node processing and coefficient operations consume work. Size caps bound the work between checks, including individual rational operations. A reduced coefficient may reach the configured bit cap. A single arithmetic step can temporarily require products or a sum of products of two bounded operands. The input, degree, coefficient count and nesting have implementation ceilings even when user-configured limits are higher. Callers requiring a hard wall-clock limit must supervise a process. Time and cancellation are operational outcomes.

## Symbolic fractions and calculus on the v0.4 development branch

These examples require a build from `development/v0.4`. The published v0.3.0 packages and playground use the earlier grammar.

### Scaling polynomials

A rational scalar can multiply a polynomial on either side. With `variables="x,y"`, `-2*(x*y+1)` and `(x*y+1)*(-2)` both equal `-2*x*y-2`. Division requires a nonzero divisor, even when the numerator vanishes. For example, `0/(x-x)` still requires review.

The engine can update existing coefficients in place. Work accounting still includes the product and accumulation for each coefficient pair, including internal zero slots in a dense polynomial. The same degree, term and coefficient limits apply.

### Rational functions in one variable

Use `answer_type="rational_function"` to compare a formula and all of its excluded inputs. For example, `1/((x-1)*(x-2))-2/((x-1)*(x-3))` agrees with `-1/((x-2)*(x-3)), x!=1`. Omitting the restriction changes the domain at 1.

Before adding two reduced fractions, VeriMath removes the common factor of their denominators to form a common denominator of least degree. Only that shared factor can then cancel with the new numerator. For multiplication and division the verifier cancels opposing factors before multiplying. All original exclusions survive. Under a degree limit of four, `1/(x-1)^4+1/(x-1)^3` can therefore be checked against `x/(x-1)^4` without building a degree-seven denominator. The limits still apply to every computed polynomial, including the one recording excluded inputs.

### Bounding coefficient growth

For larger rational polynomials, an intermediate fraction in ordinary Euclidean division can exceed the coefficient limit even when the final answer fits. The development version can sometimes prove the same identity using smaller intermediate values.

```python
from verimath import Verifier

grade = Verifier(answer_type="rational_function", bits=64)
p = "x^8+17*x^7+5*x^3+3*x-1"
q = "x^8+1"
fraction = f"({p})/({q})"
expanded = "1+(17*x^7+5*x^3+3*x-2)/(x^8+1)"
assert grade.verify(fraction, expanded).equivalent is True

with_hole = f"((x-1)*({p}))/((x-1)*({q}))"
assert grade.verify(fraction, with_hole).equivalent is False
assert grade.verify(fraction + ", x!=1", with_hole).equivalent is True
```

The verifier can bound the degree of a greatest common divisor by reducing both polynomials modulo the prime 65,537. Every coefficient denominator must remain invertible and each polynomial must retain its degree. Under those conditions every common factor over the rationals has an integer representative whose degree is unchanged by this reduction. A constant modular gcd proves coprimality. A nonconstant one only supplies an upper bound.

For factors of degree at most four, the engine can try a monic candidate of that degree when the coefficient and work limits allow it. Both divisions must have zero remainder over the rationals. Otherwise VeriMath falls back to ordinary exact division, subject to the same work and coefficient limits. The original excluded inputs remain part of the comparison.

### Automatic rational identities

The default verifier can confirm that two nonconstant rational expressions agree on exactly the same real domain. Use `x` or the single variable named by the verifier. A polynomial has the entire real line as its domain. A cancelled factor can leave an excluded point, even when its coefficient is zero.

```python
from verimath import Verifier

grade = Verifier()
assert grade.verify("1/x + 1/(x+1)", "(2*x+1)/(x^2+x)").equivalent is True
assert grade.verify("x", "x*(x^2+1)/(x^2+1)").equivalent is True
assert grade.verify("x", "x + 0/(x-1)").equivalent is None
assert grade.verify("1/(x-1)", "(x+1)/(x^2-1)").equivalent is None

typed = Verifier(answer_type="rational_function")
assert typed.verify("1/(x-1)", "(x+1)/(x^2-1)").equivalent is False
```

Write each fraction on one line. Use parentheses or braced TeX fractions, and write products explicitly after a slash. The inferred grammar accepts nonzero integer powers such as `x^(-2)`. Different formulas or domains need review because the question may restrict the variable. Use the [rational-function rubric](#rational-functions-in-one-variable) for definitive mismatches, explicit exclusions and quotients that reduce to constants such as `x/x`.

In completion and final-line modes, give a standalone result or an unconditional answer heading. A preceding math display can repeat a fraction through at most eight expressions joined by equality signs. VeriMath checks every link against the submission, including its exclusions, using the same token and work budgets. Other visible work can hide conditions and requires review.

### Cancellations in earlier calculations

In completion and final-line modes, a standalone formula immediately before a simplified answer can change its meaning. For example, cancelling `x-1` removes the evidence that the original expression was undefined at 1. Cancelling `x^2+1` preserves every real input.

```python
from verimath import Verifier

grade = Verifier(completion=True)
answer = "\n" + r"Final answer: \boxed{x+1}"
hole = r"\[(x^2-1)/(x-1)=x+1\]"
total = r"\[(x+1)*(x^2+1)/(x^2+1)=x+1\]"
assert grade.verify("x+1", hole + answer).equivalent is None
assert grade.verify("x+1", total + answer).equivalent is True
assert grade.verify("x+2", total + answer).equivalent is False

typed = Verifier(answer_type="rational_function")
assert typed.verify("x+1, x!=1", "(x^2-1)/(x-1)").equivalent is True
```

The check compares each expression in one repeated calculation with the submitted result before consulting the reference. A conflict requires review, even if the last expression agrees with the reference. A separate quotient such as `x/x` can also hide a restriction when the answer is a number. Use `answer_type="rational_function"` and include all exclusions in the answer to make its domain explicit.

The default polynomial check is limited to a separate calculation. It does not reconstruct a domain from a full derivation or verify the reasoning in prose.

### Rational expressions in several variables

Declare up to eight independent real variables with `variables`. For example, with `variables="x,y"`, the expressions `1/x+1/y` and `(x+y)/(x*y)` agree wherever both x and y are nonzero. Replacing the plus with a minus changes the function on that domain. The verifier compares exact rational coefficients after cross multiplication.

Every division retains a nonzero condition on the divisor’s numerator, in addition to restrictions inherited from both operands. Multiplication by zero, reciprocation, differentiation and raising a fraction to the zeroth power preserve those conditions. When both exclusions use the same single variable, VeriMath removes multiplicities, divides out the common polynomial factor and tests each quotient for real roots using Sturm's theorem. It never identifies different variables by their order of appearance. For several variables the verifier can confirm equal excluded sets for proportional polynomials, monomials with the same variables and a polynomial paired with a positive integer power. The verifier can also remove a factor whose nonvanishing follows from a strict constant term with same-sign even powers, an exact univariate real-root test or completion of squares for quadratics. These tests are sufficient but incomplete. Comparing `x*y/x` with `y` requires review because the first expression excludes x = 0. Use the single-variable `rational_function` rubric for its more complete real-root analysis.

Automatic mode can confirm a narrower class of identities such as `(a+b)^2` and `a^2+2*a*b+b^2`. Each expression must independently identify the same lowercase parameters. For instance, `(t^2+1)*(t+1)/(t^2+1)` agrees with `t+1` because its denominator has no real zero. Replacing the denominator and matching factor with `t^2-1` leaves two holes. A fraction, explicit multiplication, grouped product or power supplies evidence of algebraic notation. In v0.3.0, a bare sum, joined name or possible unit can require a declaration. Automatic inference cannot prove a mismatch on an unspecified domain. Use an explicit multiplication sign between names. In completion mode use a standalone expression or an unambiguous final heading. Competing conclusions, parameter bindings and possible domain restrictions can prevent extraction. When a preceding display supplies a result, the verifier checks it independently of the key. The derivation itself is outside the grading contract.

For example, with `variables="x,y"`, the fraction `x*((x-y)^2+1)/((x-y)^2+1)` agrees with `x` everywhere. Its integral in x from 0 to 1 is `1/2`. Removing both `+1` terms excludes the line x = y. The verifier requires a proof that the original domain is unrestricted and exact polynomial division before integrating a fraction as a polynomial. A positive denominator alone does not make `1/(1+x^2)` a polynomial.

### Inferred real parameters

On the v0.4 development branch, a sum such as `a+b` can identify its own parameters. Both sides must use the same names before cancellation. Supported lowercase Greek letters have the same meaning as their TeX commands. For example, `θ` matches `\theta`, while `ϕ` and `φ` remain distinct. Write an explicit product between names. A single letter, a unit or a string of adjacent letters can be ambiguous.

For an equation or inequality, each operand must identify one real parameter independently. The verifier compares complete solution sets, including endpoints and exclusions from each original denominator. A solved assignment agrees with an equation only for a singleton solution set. It cannot select a root from several. Inequalities can form a two-sided chain if both comparisons point in the same direction.

```python
from verimath import Verifier

grade = Verifier()
assert grade.verify("a+b", "b+a").equivalent is True
assert grade.verify("2θ+1", r"1+\theta+\theta").equivalent is True
assert grade.verify("t=2", "3*t+1=7").equivalent is True
assert grade.verify("t=2", "t^2=4").equivalent is None
assert grade.verify("(t+1)/(t-1)<0", "-1<t<1").equivalent is True
assert grade.verify("t/t=1", "t=t").equivalent is None
assert grade.verify("t!=0", "1/(1/t)=t").equivalent is True
```

Use a standalone answer or an unconditional final heading for these inferred comparisons and for expressions containing Greek parameters. A prior visible restriction or calculation can leave the interpretation unclear. The inferred comparison can confirm equality. Different solution sets, different names or an unproved domain require review. For a known variable and real domain, declare the variable explicitly to enable the usual predicate comparisons.

The additional syntax is bounded to 1,024 bytes per expression and eight names for multivariate arithmetic. The ordinary token, depth, coefficient, degree and work limits still apply. A high-degree relation can require review when its endpoints cannot be represented and there is no direct polynomial proof.

### Simultaneous substitution

Use `subs(expression, variable, value[, variable, value ...])` to replace one or more variables in an expression. Each target must be a distinct declared variable. All replacements use the original variables, so `subs(x-y,x,y,y,x)` gives `y-x` with `variables="x,y"`. Omitted variables keep their values. Nest calls for sequential substitutions.

| Expression | Result | Scope |
| --- | --- | --- |
| `subs(x^2,x,x+1)` | `x^2+2*x+1` | Default x |
| `diff(subs(x^3,x,2*x),x)` | `24*x^2` | Differentiate after composition |
| `subs(diff(x^3,x),x,2*x)` | `12*x^2` | Differentiate before composition |
| `subs(1/x,x,1/x)` | `x, x!=0` | Set `answer_type="rational_function"` |
| `subs((x^2-1)/(x-1),x,x^2)` | `x^2+1, x^2!=1` | Both preimages of the hole remain excluded |

Every supplied expression must be defined at the input, including an unused replacement. The body must also be defined at the resulting point. For example, `subs(x/x,x,0)` under the rational-function rubric is undefined everywhere and requires review. Cancellation cannot make it equal to 1. Intermediate degrees, coefficients, sparse terms and work all count toward the usual limits.

On the 0.4 development branch, `subs` also acts on sums and products of `exp`, `sin` and `cos` with rational polynomial arguments and coefficients. It replaces variables together in the arguments and the factors outside each function. In the following swap, each x becomes the original y and each y becomes the original x.

```python
from verimath import Verifier

v = Verifier(variables="x,y")
swap = "subs(x*sin(x-y),x,y,y,x)"
assert v.verify("y*sin(y-x)", swap).equivalent is True
assert v.verify("0", swap).equivalent is False
assert v.verify("0", "subs(sin(x)-sin(y),x,y)").equivalent is True
assert v.verify("exp(x)", "subs(exp(x),x,(x^3+x)/(x^2+1))").equivalent is True
assert v.verify("exp(x+1)", "subs(exp(x),x,(x^2-1)/(x-1))").equivalent is None
```

For these functions, each replacement must reduce to a polynomial with rational coefficients defined everywhere on the declared real domain. The final example still excludes x = 1. The same check applies even when the expression cancels to zero or the variable is unused. Nested functions such as `subs(sin(x),x,exp(y))` require review. Replacing x with 30 in `sin(x)` means 30 radians.

### Exact calculus operators

| Expression | Result | Scope |
| --- | --- | --- |
| `diff((x+1)^3,x)` | `3x^2+6x+3` | Ordinary polynomial derivative |
| `diff(x/(x+y),x)` | `y/(x+y)^2` | Declare `variables="x,y"` to hold y constant |
| `diff((x^2-1)/(x-1),x)` | `1, x!=1` | Use `answer_type="rational_function"` to preserve the hole |
| `diff(1/(x+1),x,3)` | `-6/(x+1)^4` | Use `answer_type="rational_function"` for a repeated quotient rule |
| `diff(diff(x^3*y^2,x,2),y,2)` | `12x` | Declare `variables="x,y"` for mixed partial derivatives |
| `integrate(x*y,x,-1,2)` | `3*y/2` | Declare `variables="x,y"` for a polynomial result in y |

The second argument selects a declared variable. The default is the single real variable x. An optional third argument in `diff` sets a nonnegative integer order through 128. Omitting the order gives the first derivative. Order zero evaluates the operand and retains its domain. Nest calls for mixed derivatives or repeated integrals. A rational derivative keeps excluded inputs even if its reduced value is zero.

With `answer_type="rational_function"`, differentiate grouped natural logarithms of rational expressions. Use strict extraction or a standalone conclusion such as `Final answer: \boxed{diff(ln(x^2),x)}`. Earlier conditions or calculations can require review. For `ln(P)`, the verifier proves that the reduced numerator and denominator are nonnegative on the real line. It excludes every zero of P and retains poles and canceled holes. A sign-changing input such as `ln(x)` requires review because an interval restriction cannot be represented by a finite set of excluded points. For `ln(abs(P))` or `ln(|P|)`, either sign is allowed. An identically zero argument cannot be used in either form.

| Derivative | Result |
| --- | --- |
| `diff(ln(x^2),x)` | `2/x` |
| `diff(ln(x/x),x)` | `0, x!=0` |
| `diff(x^2-2*ln(abs(x-1)),x)` | `2*x-2/(x-1)` |
| `diff(ln((x-1)^4),x,4)` | `-24/(x-1)^4` |
| `diff(ln(x^2)-ln(x^2),x)` | `0, x!=0` |

The first derivative of each supported logarithm is P′/P. VeriMath combines these derivatives linearly with derivatives of rational terms, then differentiates further on the same domain. A logarithmic term needs a positive derivative order and can be scaled by a rational constant. Products with a nonconstant factor, division by a logarithm and ungrouped arguments require review.

Definite integration evaluates polynomial terms at exact rational bounds in the supplied order. The univariate rational-function rubric requires the original expression to be defined on the whole real line. On the v0.4 development branch, it also handles [some nonpolynomial fractions](#definite-integrals-with-a-rational-antiderivative). For example, `integrate((x^2+1)/(x^2+1),x,0,1)` equals 1. The same expression with `x^2-1` in place of `x^2+1` requires review, even if both integration bounds avoid the holes. Variable bounds, integrands with excluded points, indefinite integrals and general transcendental differentiation require review. The parser accepts the operator spellings above. It does not infer calculus operations from a question or from arbitrary TeX. The same token, depth, degree, coefficient and work limits apply to intermediate expressions and comparisons.

### Definite integrals with a rational antiderivative

On `development/v0.4`, use `answer_type="rational_function"` to evaluate a rational integrand with a rational antiderivative. The integrand must be defined on the entire real line, even outside the integration interval. Bounds must be exact rational constants.

```python
from verimath import Verifier

grade = Verifier(answer_type="rational_function")
area = "integrate(2*x/(1+x^2)^2,x,0,1)"
assert grade.verify("1/2", area).equivalent is True
assert grade.verify("1/2", "integrate(2*x/(1+x^2)^2,x,1,0)").equivalent is False
assert grade.verify("-2", "integrate(1/x^2,x,-1,1)").equivalent is None
assert grade.verify("0", "integrate(x/(1+x^2),x,-1,1)").equivalent is None
```

The first integrand has primitive `-1/(1+x^2)`. Reversing the bounds changes the sign. The third example crosses a pole. The last integral is zero by symmetry, but its antiderivative needs a logarithm and falls outside this method.

After polynomial division, write the proper part as `R/Q` in lowest terms with monic Q. Differentiating a pole increases its order by one. A proper rational primitive therefore has the form `U/D`, where `D = gcd(Q,Q')` and `deg U < deg D`. Set `W = Q/D`. Differentiating `U/D` and clearing the denominator gives

```text
W U' - (Q'/D - W') U = R
```

For a monomial `x^k` in U the leading coefficient on the left is `k - deg D`, which cannot vanish in this range. VeriMath solves for the coefficients from highest to lowest and requires the residual polynomial to vanish exactly. It then evaluates the primitive at both bounds. A nonzero residual, an original exclusion, or a limit on the work or coefficient size leaves the comparison for review.

### Derivatives of inverse tangent

On the v0.4 development branch, use `diff(atan(R),x)` with a grouped rational expression R. You can also write `arctan`, `arctg`, `\arctan`, `\arctg` or the corresponding TeX operator name, such as `\operatorname{arctg}(2x)`. [Automatic rational identities](#automatic-rational-identities) cover nonconstant rational results, including explicit derivatives of quotients. Use the rational-function rubric to check differing domains, constant results or an explicit restriction.

```python
from verimath import Verifier

grade = Verifier()
assert grade.verify("1/(1+x^2)", "diff(atan(x),x)").equivalent is True
assert grade.verify("-2*x/(1+x^2)^2", "diff(arctan(x),x,2)").equivalent is True
assert grade.verify("-1/x^2", "diff(1/x,x)").equivalent is True

slope = "diff(atan(1/x),x)"
assert grade.verify("-1/(1+x^2)", slope).equivalent is None
typed = Verifier(answer_type="rational_function")
assert typed.verify("-1/(1+x^2)", slope).equivalent is False
assert typed.verify("-1/(1+x^2), x!=0", slope).equivalent is True
```

For a reduced fraction P/Q, the [chain rule for inverse tangent](https://dlmf.nist.gov/4.24.E9) gives (P′Q − PQ′)/(P² + Q²). The denominator is positive for every real input because P and Q have no common root. The derivative still excludes every point where the original expression was undefined. This includes both poles and holes removed by cancellation.

Use a positive derivative order for a variable inverse tangent. You can add rational terms, multiply by rational constants and differentiate again. With `answer_type="rational_function"`, you can also add supported logarithms. A product such as `x*atan(x)`, the power `atan(x)^2` and the undifferentiated function `atan(x)` require review.

### Symbolic sine and cosine notation

In the v0.4 development version, a sine or cosine call can take one real variable without parentheses. The default variable is `x`. A declared multi-letter name also counts as one symbol. A sign must touch its symbol in this shorthand. Group a signed argument when the function name carries a power, as in `sin^2(-x)`. Keep the function name and the argument on the same line.

```python
from verimath import Verifier

grade = Verifier()
assert grade.verify("1", r"\sin^2 x + \cos^2 x").equivalent is True
assert grade.verify("sin(x)", "sin -x").equivalent is False
assert grade.verify("sin(x)^2", "sin x^2").equivalent is None
assert grade.verify("sin(2*x)", "diff(sin^2 x,x)").equivalent is True

angles = Verifier(variables="theta")
assert angles.verify("cos(theta)", r"\cos theta").equivalent is True
```

A power written on the function name applies to its value. Write `sin^2 x` or `(sin x)^2` for a square of a sine, and `sin(x^2)` for a sine of a square. Use positive integer powers and put multi-digit exponents in braces, as in `\cos^{10} x`. Group the angle if it is a product or sum. For example, `sin x + y` means `sin(x) + y`. Write `(sin x)*y` or `sin(x*y)` to specify which quantity the factor multiplies.

For a supported special angle, square the grouped value explicitly, as in `sin(30°)^2`. Automatic mode leaves `sin^2(30)` for review. An explicit multivariate domain retains its existing radian convention for grouped arguments. Symbolic tangent and negative function exponents remain unsupported.

### Exponential and trigonometric identities

Use `exp(P)`, `sin(P)` and `cos(P)` with rational polynomial arguments in real variables. Compare expressions as functions of their declared variables. A difference at even one input disproves an identity. A few matching samples cannot establish one.

```python
from verimath import Verifier

v = Verifier(variables="x,y")
assert v.verify("sin(x+y)", "sin(x)*cos(y)+cos(x)*sin(y)").equivalent is True
assert v.verify("(1+x*y)*exp(x*y)", "diff(diff(exp(x*y),x),y)").equivalent is True
assert v.verify("1", "cos(x)^2+sin(y)^2").equivalent is False
assert v.verify("1", "sin(x)/sin(x)").equivalent is None
assert v.verify("sin(1)-cos(1)", "integrate(x*sin(x),x,0,1)").equivalent is True
```

The default variable x supports `diff(sin(x^2),x)` and `exp(x)/exp(x)`. Use `variables="x"` to specify radians for ordinary rational numbers such as `sin(1)`. Automatic mode leaves ambiguous unmarked numerical angles such as `sin(30)` for review. The existing marked degree and special π angles keep their meanings. Write `exp(x)` for the natural exponential. An ordinary letter e carries no implicit value. In automatic mode, a scalar exponential value such as `exp(1)` compared with a nonconstant expression such as `exp(x)` requires review. Declare `variables="x"` to compare them as functions.

Internally each summand has the form C exp(H). The coefficient C and exponent H are polynomials with Gaussian rational coefficients. Euler’s formulas express sine and cosine using opposite imaginary exponents. Multiplication adds exponents and differentiation replaces C by C′ + C H′. Equal exponents merge. To see why unequal sums prove distinct functions, choose a rational input avoiding all phase collisions and the zeros of one nonzero coefficient in their difference. Such an input exists because a finite product of nonzero polynomials cannot vanish on every rational tuple. At this input the exponents are distinct algebraic numbers. The [Lindemann–Weierstrass theorem](https://github.com/leanprover-community/mathlib4/blob/28937b8d861110361b10e1743d8059f5ce64e728/Mathlib/NumberTheory/Transcendental/Lindemann/Basic.lean#L86) gives linear independence of their exponentials over the algebraic numbers.

For rational endpoints, the verifier looks for a polynomial A with A′ + H′ A = C. Then A exp(H) is an antiderivative of C exp(H). For constant nonzero slope, repeated integration by parts terminates. More generally, the leading monomial of H′ A determines the next term of A, since differentiation strictly lowers a monomial. Only a zero remainder certifies the antiderivative. This is a restricted case of the [polynomial Risch differential equation](https://github.com/sympy/sympy/blob/25840cae62b70c4f3cd5ed6f534f0d377718a561/sympy/integrals/rde.py#L463-L496).

| Integral | Result | Reason |
| --- | --- | --- |
| `integrate(2*x*exp(x^2),x,0,1)` | `exp(1)-1` | The polynomial coefficient A is 1 |
| `integrate(y*exp(x*y),x,0,1)` | `exp(y)-1` | With `variables="x,y"`, the identity includes y = 0 |
| `integrate(exp(x*y),x,0,1)` | Review | A would have to divide by y |
| `integrate(exp(x^2),x,0,1)` | Review | No polynomial A satisfies the equation |

Division requires a nonzero rational multiple of a real exponential. Variable poles, general nested functions, symbolic tangent and transcendental equations require review. Each intermediate sum allows up to 128 distinct exponents and 4,096 combined entries, including exponents and coefficient monomials. The existing work and size limits may stop a calculation earlier.

### Finite limits and Taylor polynomials

In the polynomial or rational-function rubric, take a limit or expand in one real variable with rational coefficients. For a variable denominator, set `answer_type="rational_function"`. Centers and finite limit points must be rational. This univariate rubric also supports finite results at `inf` or `-inf`.

The [elementary functions](#exponential-and-trigonometric-identities) above and polynomials in several variables support finite points. With `variables="x,y"`, the second argument selects the coordinate to vary. All other declared variables remain symbolic. A nonzero phase at the center stays exact.

| Expression | Result | Reason |
| --- | --- | --- |
| `limit((x^2-1)/(x-1),x,1)` | `2` | The reduced formula approaches 2 from both sides |
| `limit(1/x,x,-inf)` | `0` | The denominator has higher degree |
| `limit(1/x,x,0)` | Review | A pole has no finite two-sided limit |
| `taylor(1/x,x,2,2)` | `3/2-3*x/4+x^2/8` | Degree two in the original x |
| `coeff(1/x,x,2,2)` | `1/8` | Coefficient of `(x-2)^2` |
| `taylor((x^2-1)/(x-1),x,1,2)` | Review | The source is undefined at 1 |
| `taylor(exp(x),x,1,1)` | `exp(1)*x` | The constant and linear terms combine |
| `coeff(sin(x),x,0,3)` | `-1/6` | Third derivative divided by 3 factorial |
| `coeff(exp(x*y),x,0,3)` | `y^3/6` | Hold y fixed |
| `limit(cos(x+y),x,0)` | `cos(y)` | Preserve the other coordinate |
| `coeff((x/x)*exp(y),x,0,0)` | Review | Cancellation cannot remove the hole |

A finite limit uses the original function on a punctured neighborhood. A Taylor expansion requires the original function to be defined at its center. Once computed, the Taylor polynomial is defined everywhere, even at a different point where the source had a hole. The coefficient of order n equals the nth derivative at the center divided by n factorial. For rational functions VeriMath uses exact truncated polynomial division.

For an elementary term `C exp(H)`, write the phase as a polynomial in `t = x-a` with constant term H₀. Keep `exp(H₀)` symbolic and use `B′ = H′ B` with `B(0) = 1` to compute the coefficients of `exp(H-H₀)`. Multiply by the expansion of C and combine terms with equal phases at the center. For a related approach to exact series, see [SymPy's polynomial ring series](https://docs.sympy.org/latest/modules/polys/ringseries.html).

Orders start at zero, include the requested power and cannot exceed 128 or the configured degree limit. The degree of each intermediate polynomial includes all parameters. A coefficient can fit when the full Taylor polynomial would be too large. Translated amplitudes, phases and exponential coefficient tables share a limit of 4,096 monomials per source term. These operators make no claim about convergence away from the center.

## Polynomial equations

With `variables="x,y"`, an equation asks for its zero set over the declared real coordinates. Move both sides to the left and divide by the first nonzero rational coefficient in a fixed monomial order. For example, `(x-1)^2+y^2=4` and `2x^2+2y^2-4x=6` have the same normalized polynomial. This proves equality for equations of any supported degree. A zero polynomial holds everywhere. A nonzero constant has no solutions.

Different normalized affine equations have different solution sets. In higher degrees, different polynomials can vanish at the same points. On `development/v0.4`, two declared coordinates enable a further [quadratic comparison](#quadratic-equations-in-a-real-plane). Different residuals of higher degree can still require review. Variable denominators, restrictions, chained equations and comparisons between a polynomial and an equation also need review. Use a separate assignments rubric for a system. In completion mode, submit one standalone equation, optionally under an answer heading or “The equation is”.

Automatic grading can confirm an identity when both residuals involve both `x` and `y` and differ only by a nonzero rational scale. For instance, `x+y=1` agrees with `2-2x=2y`. Without a declared domain, `x+y=2` stays in review against either equation. On `development/v0.4`, the explicit polynomial graph `y=P(x)` can also agree with a planar implicit equation. For example, `y=(x-1)^2` agrees with `x^2-2x-y=-1` in either order. The implicit residual must be exactly a nonzero rational multiple of `y-P(x)`. Variable denominators, extra coordinates, additional conditions and a different output such as `f(x)` remain outside this comparison. Distinct residuals across these two forms require review.

### Earlier claims about a line

In completion mode VeriMath checks recognized earlier line claims against the submitted equation before comparing it with the reference. Blank lines, intervening explanations and repeated displays cannot erase a conflicting claim. For a line derivation such as `y-1=x-3 \implies y=x-2`, every equation in the chain must hold. An intercept needs a named axis. A given line can play a separate role in a construction. The verifier checks explicit statements about the answer, without certifying the entire geometric argument.

| Earlier statement | Boxed line | Result against `x-y=2` |
| --- | --- | --- |
| The slope is 1. The line passes through (3,1). | `y=x-2` | Equivalent |
| The x-intercept is (2,0). | `y=x-2` | Equivalent |
| The x-intercept is (0,-2). | `y=x-2` | Review even though the point lies on the line |
| The slope is 8. We simplify. | `y=x-2` | Review |
| `x-y=7` | `y=x-2` | Review |

On `development/v0.4`, a compact label such as `Slope=2` or `x-intercept: 2` supplies a claim to check. The verifier distinguishes a bullet before a label from a minus sign before an equation.

```python
from verimath import Verifier

grade = Verifier(completion=True)
end = r"The equation of the line is \boxed{y=2x-4}."
assert grade.verify("2x-y=4", "Slope=2.\n- x-intercept: 2.\n" + end).equivalent is True
assert grade.verify("2x-y=4", "This graph is x-y=7.\n" + end).equivalent is None
assert grade.verify("2x-y=4", "- sqrt(4)+2x-y=6.\n" + end).equivalent is None
```

The last equation simplifies to `2x-y=8`, which conflicts with the box. If a sentence names an equation and a point or slope, both must agree with the submitted line. See also [how a construction distinguishes two lines](#a-given-line-and-a-constructed-line).

Use a heading such as “The equation of the line is” before the final box. The line history check accepts up to 16 earlier claims in 8,192 bytes of visible history, with up to 256 bytes per mathematical expression. The final equation, previous displays and property checks share the configured token and work budgets. In arithmetic following an explicit point substitution, `3(1)` can mean multiplication by an integer coefficient. Calculations with slash division or powers require explicit multiplication. Decimal repetitions stay outside this rule.

### Worked Cartesian equations

In completion mode an immediately preceding display can confirm the same equation. For example, `\[2x+2y=2\]` followed on the next line by `The equation of the line is \boxed{x+y=1}.` gives one result. Both expressions must parse under the same grammar, share the token and work budgets and have identical normalized residuals. A contradictory display, multiple boxes or a restricted branch needs review. Recognized geometric labels and measurements must also agree with the submission.

The 0.4 development branch extends automatic comparison to affine planes whose residuals retain all three coordinates `x`, `y` and `z`. For example, `x+y-z=4` agrees with both `2x+2y-2z=8` and `z=x+y-4`. A changed plane stays in review unless the real variables are declared with `variables="x,y,z"`. The automatic rule excludes nonlinear surfaces and coordinates that disappear through cancellation. A separate labelled equation can follow arithmetic for coefficients or a radius. An earlier conflicting equation or a restriction can prevent a decision.

In automatic completion mode on the 0.4 development branch, a worked line or axis-aligned conic can end in a separately labelled box. For example, `Expanding gives \(2x^2+8y^2=8\).` followed by `The equation of the ellipse is \boxed{x^2/4+y^2=1}.` confirms `x^2+4y^2=4`.

This rule requires a calculation step or an explicit restatement such as “We obtain” on its own line, with one to eight earlier coordinate equations inside `\(…\)` or `\[…\]`. VeriMath checks every concrete equation against the final box up to nonzero rational scale. They share one token and work budget. A recognized symbolic template such as `(x-h)^2+(y-k)^2=r^2` introduced as the standard form can explain the parameters, but cannot confirm the answer on its own. A different earlier equation, even one intended as a given, can require review. So can a restricted branch, an alternative or a competing answer. Equation agreement alone proves neither the derivation nor the existence of a real curve.

### Quadratic equations in a real plane

On `development/v0.4`, declaring two real coordinates enables exact comparison when both normalized residuals have total degree at most two. The comparison covers rotated and translated curves, pairs of lines, repeated lines, single points and empty sets.

```python
from verimath import Verifier

plane = Verifier(variables="x,y")
assert plane.verify("x=y", "(x-y)^2=0").equivalent is True
assert plane.verify("x=y", "x^2=y^2").equivalent is False
assert plane.verify("x^2+y^2=0", "2*x^2+(x-y)^2=0").equivalent is True
assert plane.verify("x^2+y^2=1", "x^2+y^2=2").equivalent is False
assert plane.verify("x=y", "(x-y)^3=0").equivalent is None
```

The first equation pair describes one line. In the second pair the point `(1,-1)` lies on just one of the two sets. The third pair has only the origin as a real solution. Two equations with no real points also agree, even if their coefficients differ.

A proper real conic or a pair of distinct lines determines its quadratic polynomial up to nonzero scale. For the exceptional cases VeriMath compares the real point, the underlying line or the empty set. It uses exact rational arithmetic and checks the same resource limits as the rest of the comparison.

This rule compares equations over the whole declared real plane. It does not assign a domain to an automatic answer, remove a denominator restriction or assume that a higher power preserves the zero set. Without declared coordinates, distinct residuals still require review.

### Repeated Cartesian results

In completion mode a repeated display must agree with the boxed equation and any earlier recognized results. With automatic coordinates or a declared `x,y` plane, `\implies`, `\Rightarrow` and `\Longrightarrow` can separate complete equations. VeriMath requires each equation to have the same normalized residual as the submission. A single one-way implication cannot establish equality of solution sets.

VeriMath checks earlier statements such as “I got” and “We found” against the submitted line or curve, including a bold heading followed by a formula. An earlier equation in the same sentence still matters. A given line or a calculation at a specified point can describe a separate object. A withdrawn or tentative result requires review.

An earlier calculation may also simplify a number on the right of the equation. In `x^2+y^2=(2*sqrt(5))^2=20`, both values must reduce to the same exact rational. This rule allows up to eight values and applies only to the work before the answer. Keep one equation in the final box. A conflicting result introduced by a phrase such as “From this we get” still requires review, even when a later display repeats the box.

```python
from verimath import Verifier

line = Verifier(completion=True).prepare("x-y=2")
reported = r"**We found** \(2*x-2*y=4\)."
final = r"The equation of the line is \boxed{y=x-2}."
assert line.verify(reported + "\n" + final).equivalent is True
assert line.verify(reported.replace("=4", "=6") + "\n" + final).equivalent is None
assert line.verify("y=0, I derived y=x-2.\n" + final).equivalent is None

unit = Verifier(completion=True).prepare("x^2+y^2=1")
answer = r"The equation of the circle is \boxed{x^2+y^2=1}."
work = r"Expanding gives \(x^2+y^2-1=0 \implies 2*x^2+2*y^2=2\)."
assert unit.verify(work + "\n" + answer).equivalent is True
assert unit.verify(work.replace("=2", "=4") + "\n" + answer).equivalent is None

calculation = "We obtain:\n" + r"\[x^2+y^2=(2\sqrt{5})^2=20\]"
circle = Verifier(completion=True).prepare("x^2+y^2=20")
box = r"The equation of the circle is \boxed{x^2+y^2=20}."
assert circle.verify(calculation + "\n" + box).equivalent is True
assert circle.verify(calculation.replace("=20", "=21") + "\n" + box).equivalent is None
```

In work before a repeated conic display, a calculation such as `x^2/a^2 - 9*y^2/(4*a^2) = 1` can use a separate statement `\(a^2=18\)`. The checker uses only the submission's explicit positive integer square for `a` or `b`. It substitutes into the numerator, denominator and domain restrictions. Odd powers, incompatible declarations and any remaining coordinate exclusions require review. The final equation must still have rational polynomial sides. A perpendicular bisector in a circumcircle construction must contain the circle center.

These checks cover explicit declarations and calculations. They do not evaluate unrestricted prose or prove a construction correct. Each sequence is limited to eight equations and each step of a chain to 256 bytes. All steps use the submission's token and work budgets.

### Named real curves

In completion mode a label like “The equation of the circle is” makes a claim about the submitted equation. VeriMath checks this claim before it compares the equation with the reference. For example, a point, an empty locus or a pair of lines cannot confirm a nondegenerate conic. A circle also satisfies the ellipse label.

```python
from verimath import Verifier

circle = Verifier(completion=True).prepare("x^2+y^2-2*x+4*y=0")
answer = r"The equation of the circle is \boxed{(x-1)^2+(y+2)^2=5}."
assert circle.verify("The radius is sqrt(5).\n" + answer).equivalent is True
assert circle.verify("The radius is 5.\n" + answer).equivalent is None
assert circle.verify(answer.replace("circle", "line")).equivalent is None
```

A named line or plane requires a nonconstant affine equation. For a named quadratic curve, the verifier uses the determinant and signs of its rational coefficients, including the mixed term `x*y`. This distinguishes real circles, ellipses, parabolas and hyperbolas even after rotation or translation. Bare equations still use the polynomial comparison rules above.

VeriMath can also check explicit statements of a rational center, a parabola vertex, a point on the curve, or a positive circle radius or diameter. The parabola check applies to both `y=P(x)` and implicit quadratic equations. A point on a parabola qualifies as its vertex only when the normal there is parallel to the axis. It keeps a contradictory or unparseable recognized claim in review. Up to eight claims of at most 256 bytes each share the equation's token and work limits. This check covers direct statements in the visible answer. It cannot certify every step of a geometric proof.

### A given line and a constructed line

In automatic completion mode, VeriMath can distinguish a given line from a requested parallel or perpendicular line through a stated integer point. For example, this response agrees with `x-2y=0`.

~~~text
To find the equation of the line passing through point (2,1) and perpendicular to the line \(2x+y=5\):
Rewrite the given line \(y=5-2x\).
Use the point-slope form: \[y-1=\frac{1}{2}(x-2) \implies x-2y=0\]
The equation of the line is \(\boxed{x-2y=0}\).
~~~

The opening sentence identifies the given equation. A statement such as `The slope \(m_1\) of the given line is -2` describes the source. For a perpendicular construction the submitted slope must be its negative reciprocal. For a parallel construction the slopes must agree. An explicit point-slope step marks the switch to the requested line. Before that step, each coordinate equation must restate the given line. After it, at least one equation must confirm the box, and all must agree with it. The check includes each equation in a TeX `\implies` chain. The box must also pass through the point and have the stated direction. VeriMath checks both conditions with exact rational arithmetic, independently of the answer key.

This rule covers a single construction with both coordinates present in each line. It allows up to 16 concrete equations before the box, including the given, under a shared token and work budget. Coincident lines, a changed point, conflicting rewrites and restrictions require review. The rule checks the stated equations and geometry. It does not certify every sentence of the explanation.

## Interval answers

**Development.** Two comma-separated open pairs containing infinity can agree on both exact endpoints, as in `(-∞,1/2)` and `(-inf,0.5)`. Automatic comparison makes only this positive claim. Different endpoints, a predicate on just one side or a finite pair still require an explicit interpretation. Use `answer_type="interval"` to compare real solution sets. In completions, intermediate ranges, separate cases and qualified conclusions may leave the answer ungraded.

An explicit membership statement, such as \(x \in (0,1]\), denotes the real numbers satisfying it. Use `x in`, `x ∈` or `x \in` with an interval or a union of intervals. The union operators are `∪` and `\cup`. A union and a half-open interval are also recognizable without a membership statement. A bare `(a,b)` or `[a,b]` could be an ordered pair or a list. In auto mode, such an answer needs explicit interval meaning in the same input. A caller can also declare that the question asks for an interval.

Endpoints may be rational constant expressions or open infinities on the appropriate side. VeriMath v0.2.0 additionally accepts a finite endpoint that simplifies to a rational plus a rational multiple of one real square root. The existing arithmetic limits apply to its coefficients. Separate endpoints with a comma or semicolon. Parentheses exclude an endpoint and square brackets include it. TeX's paired `\left` and `\right` may size either interval delimiter. Equal finite endpoints give a singleton if both ends are closed and the empty set otherwise. Reversed finite endpoints are rejected as inconclusive. Open negative and positive infinity may be written with `∞`, `inf` or `\infty`. A scalar and an interval have different answer types.

For each finite endpoint, the verifier records how many intervals cover the point and how many cover the open segment immediately to its right, relative to the segment on its left. Membership means that at least one interval covers the location. The same boundary representation used for inequalities makes overlaps, duplicates, isolated points and open holes comparable exactly.

### Real exclusions and paired roots

**Development.** In automatic or interval grading, `ℝ` and `x ∈ ℝ` denote the entire real line. Remove a finite list of points with `ℝ ∖ {0, 1}` or `\mathbb{R} \setminus \{0,1\}`. The TeX forms `\smallsetminus` and `\backslash` are also supported. An empty list removes nothing. Duplicate points count toward the limit of 64 entries but create just one hole. Ambiguous digit grouping such as `ℝ ∖ {1,000}` requires review. Write `ℝ ∖ {1000}` for one exclusion or `ℝ ∖ {0, 1}` for two.

With `answer_type="interval"`, write `x ∈ {-2, 2}` or `x \in \{-2,2\}` for a complete finite solution set. Use `x ∉ {-2, 2}` or `x \notin \{-2,2\}` for its complement. Each point must be a closed real constant that the interval solver can order exactly. Order and repetition do not affect equality. The same 64-entry limit applies before deduplication. For a different subject, set `variable` explicitly. Automatic grading leaves these finite membership statements for review. The separate `set` rubric compares collections of values.

A solved pair such as `x = ±sqrt(2)` denotes both roots. Use `x = ±(1+sqrt(2))` to apply the sign to a sum. An ungrouped sum, repeated signs, a free parameter or a bare `±` expression goes to review. The two signs of zero denote one point. The same exact boundary rules as for intervals apply to both forms.

```python
from verimath import Verifier

grade = Verifier(answer_type="interval")
assert grade.verify("x^2 != 2", r"ℝ ∖ {-sqrt(2), sqrt(2)}").equivalent is True
assert grade.verify("x^2 = 2", r"x = \pm\sqrt{2}").equivalent is True
assert grade.verify("x = 2", "x = ±2").equivalent is False
assert grade.verify("x^2 = 4", "x ∈ {2, -2}").equivalent is True
assert grade.verify("x != 2", "x ∉ {2, -2}").equivalent is False
assert grade.verify("x = 1", "x ∈ {1, 1/0}").equivalent is None
assert grade.verify("x = 3", "x = ±1 + 2").equivalent is None
```

Submit the entire set or pair on one line. In a completion, place it alone or under a neutral answer heading or an unambiguous matching range heading. A worked derivation before a finite list, complement or paired solution goes to review. To compare a bare open interval with a predicate, select the interval rubric explicitly.

For a literal interval following a stated domain, the verifier can check that every submitted point belongs to that domain. For example, after `The domain is \(x ∈ ℝ ∖ {0}\).`, a solution of `[-1,0)` respects the restriction. A solution of `[-1,0]` requires review. A separate, unlabelled `x ≠ a` or explicit membership list may itself be an answer. The interval must then describe precisely that set. A pair of roots followed by just one root can also require review. A separately stated count or another named quantity can be a different answer. When a count directly follows a pair with an integer magnitude in the same sentence, the count must also agree with the number of distinct roots. These checks cover explicit statements and do not validate an entire natural-language derivation.

The verifier checks up to eight explicitly excluded points against the submitted interval or the solution set of a real equation or inequality. Write each point with its variable, as in `Exclude x=0 and x=3.` Plain values may be signed integers, decimals or fractions. In this example, `0<x<3` respects both exclusions and `0<x<=3` requires review. A mixed list such as `Exclude y=4 and x=2.` cannot be used as evidence for `[1,3]`. Ambiguous, incomplete and unsupported lists require review.

An interval displayed as the result of an exclusion must agree with the final set. A domain may be broader, provided it contains the submitted solution and omits the points removed in that statement. If a local `For` condition introduces an individual calculation and the response explicitly combines cases, the earlier interval must equal the intersection of the final solution and that condition. For example, the part of `[1,3]` with `x<2` must be `[1,2)`. Including 2 in that part requires review. These checks use the original token and work limits.

### Agreement across open range claims

On `development/v0.4`, a heading can name the parameter whose values make up the range. If the response gives the range more than once, the verifier can check up to eight earlier claims. Each must state the same role and subject. Each bound, membership statement or interval must describe exactly the boxed set.

```python
from verimath import Verifier

grade = Verifier(completion=True)
key = "(2,inf)"
heading = r"The range of real values for \(k\) is "
claim = heading + r"\(k>2\)."
last = heading + r"\boxed{(2,\infty)}"
assert grade.verify("k>2", last).equivalent is True
assert grade.verify("m>2", last).equivalent is None
assert grade.verify(key, claim + "\n" + last).equivalent is True
assert grade.verify(key, claim.replace("k>2", "k>=2") + "\n" + last).equivalent is None
assert grade.verify(key, last.replace("(2,", "(3,")).equivalent is None
```

Repeated claims must account for the whole visible response before the box. A change of subject, a conditional answer or a conflicting endpoint prompts review. A single named range can also answer a solved inequality on the same parameter. An earlier numerical assignment to that parameter prompts review. A coordinate substitution such as `x = k` alone does not assign a number to `k`.

Before accepting a labelled open interval, VeriMath checks up to eight short solved bounds on separate lines. A standalone `x > 0` conflicts with `(2,inf)`. A premise such as `Since \(x>0\), we can divide.` is consistent because every member of `(2,inf)` satisfies it. A premise cannot establish the answer by itself. The checks share the token and work limits with the final answer. They do not validate an arbitrary derivation.

## Declaring the answer type

By default, `(0,1)` can mean an open interval or an ordered pair. Set `answer_type` from the question or trusted dataset metadata. It governs both reference and candidate, including prepared references. The supported settings are `auto` (the default), `count`, `interval`, `mixed_number`, `ratio`, `tuple` and `set`. VeriMath v0.2.0 also accepts `complex`, `linear_factorization`, `matrix`, `periodic`, `rational_function` and `tuple_set`. A choice alphabet selects a separate domain.

| Type | Accepted answers | Equality |
| --- | --- | --- |
| `count` | An exact expression whose value is a nonnegative integer, including numerical binomial coefficients | Equal integer values |
| `interval` | Bare intervals, unions, supported real predicates, `∅`, `\emptyset` or `\varnothing` | Identical membership on the real line, including each endpoint |
| `mixed_number` | A whole mixed numeral or an exact rational expression | Equal as reduced fractions, including sign |
| `ratio` | Up to 64 ordered nonnegative rational parts separated by colons, or a rational quotient | Equal after dividing each vector by its first positive part |
| `complex` | A single complex value, with `i` for the imaginary unit | Exact equality of real and imaginary components. [Conjugation, branch choices and limits](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/complex-numbers.md) |
| `linear_factorization` | A univariate integer polynomial of degree at least two as the key, and a submitted product of primitive integer linear factors with optional integer content | Compare expansions exactly. Expanded answers and unsplit higher-degree factors go to review. [Examples and boundaries](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/named-polynomials.md) |
| `rational_function` | Rational expressions in one declared real variable with optional explicit exclusions such as `x+1, x!=1` | Identical values and domains, including exclusions before cancellation. [Examples and limits](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/rational-functions.md) |
| `tuple_set` | An optionally braced list of ordered tuples of exact real constants | Equal sets of tuples. Each coordinate keeps its position. [Examples and bounds](#finite-sets-of-ordered-solutions) |
| `tuple` | Parenthesized comma-separated constants, including `()` and the singleton `(v,)` | Equal length and equal values at every index |
| `set` | Finite constants in `{…}` or `\{…\}`, or an empty-set symbol | Each value in either set occurs in the other |

Intervals use the existing rational-endpoint grammar and may use a declared variable in predicates. In tuples and finite sets each entry is a real constant in the rational and square-root grammar. Each value has a unique square-free coefficient representation. Tuple comparison uses that representation component by component. A finite set stores each distinct representation once. Its internal sort order has no mathematical significance.

Collection entries use commas. A tuple permits a trailing comma. Braces distinguish singleton sets from scalars. Parenthesized tuples and escaped set braces accept matched TeX sizing delimiters. The `tuple` and `set` rubrics send nested collections, free variables in listed entries and bare comma lists to review. VeriMath v0.2.0 also accepts set operations and set-builder notation over an explicitly finite domain. See [polynomial filters on finite sets](#polynomial-filters-on-finite-sets) for the 0.4 development behavior. Each input may contain at most 64 entries before duplicate removal. The entire operand shares its token, work, depth and byte budgets. An undefined entry leaves the entire answer ungraded. [Usage examples](python.md#declaring-the-answer-type)

On the 0.4 development branch, automatic grading also confirms two matching parenthesized tuples with 3 to 64 closed exact real constants. For example, `(1/2, sqrt(8), -3)` agrees with `\left(0.5, 2\sqrt{2}, -6/2\right)`. Each position and repeated entry matters. A different value, order or length requires review in automatic mode. Supply the tuple rubric to reject differences decisively.

Separate a three-digit entry from a preceding integer with a space after the comma, as in `(100, 200, 300)`. Compact forms such as `(1,234,567)` or `(10,000, 20,000, 30,000)` could contain grouped digits and require review automatically. Three-digit groups with leading zeros can still be ambiguous after whitespace, as in `(1, 000, 000)`. A declared tuple rubric defines every comma in the outer tuple as an entry separator. The automatic rule still requires at least three entries even when the answer contains a trailing comma.

In completion mode, use a standalone tuple or a neutral final answer heading, such as “Final answer:” or “The ordered triple is”. The latter heading requires exactly three entries. Other visible work, including an independently named coordinate subject or a competing order, requires review. Use the explicit tuple rubric with trusted type information. Automatic grading leaves bare finite pairs, nested collections and entries with free variables unresolved.

In v0.2.0, `{x in {-2,-1,0,1,2} | x^2=4}` and `{-2,2}` produce the same finite set. Parenthesize mixed operations, for example `({1,2} ∪ {3}) ∖ {2}`. The input limit of 64 listed entries applies across the whole expression. [Syntax, predicate domains and focused benchmarks](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/finite-set-operations.md)

In v0.2.0, a declared choice may also follow a calculation with an explicit selection clause, such as `The sum is 4, which corresponds to option \\boxed{B}.` The choice alphabet comes from the question. [Extraction limits and examples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/choice-conclusions.md)

A complete option review can also support a final selection. The response must judge every supplied label exactly once. If it selects the correct statement, exactly one judgment must be affirmative. If it explicitly selects the incorrect or false statement, exactly one judgment must be negative. The boxed label must match that unique judgment. A missing judgment, a tie or disagreement with the final box sends the response to review. A choice verdict compares the submitted label to the supplied key. [Examples and source-question checks](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/option-reviews.md)

On the 0.4 development branch, “This statement is false” can close an open labelled row. A mathematical implication in the option itself may precede the verdict. A conditional instruction about the submission, a second verdict or a retraction requires review. If an explanation discusses truth and falsity, the judgment must name its label explicitly.

For a complete review, a heading such as **Conclusion** can introduce “The false statement is B.” The stated criterion must agree with the introduction and all the individual judgments. An instruction to disregard a row or an expression of uncertainty inside it can invalidate the selection.

An earlier choice such as “I chose A” or “The true statement is **A**” conflicts with a later selection of B, even when the label uses Markdown emphasis. A result that introduces the box directly must also agree with the selection. For example, “The sum is 4, which matches option A.” immediately followed by a boxed B requires review. An empty answer heading between these lines does not resolve the conflict. A discussion of how individual cases correspond to different options can precede a separate conclusion.

In v0.2.0, automatic grading also recognizes a finite set written with displayed TeX braces and at least two listed constants. Entries may repeat. For example, `\{1,2\}` equals `\{2,1,2\}`, and `\{\}` equals `∅`. A singleton such as `\{1/2\}` still needs an explicit set rubric because braces around a single value can mean its fractional part. [Completion forms, limits and evidence](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/listed-sets.md)

### Point names before an explicit choice

On `development/v0.4`, a point name in the calculation can share a letter with a choice. “The distance between” identifies two points. A phrase such as “the vertices” can introduce two to eight distinct point names. The final name must follow “and”. A coordinate heading can also introduce points with two or three coordinates, including signed variables and single-digit subscripts.

```python
from verimath import Verifier

grade = Verifier(choices="ABCD", completion=True)
work = r"Coordinates: \(A(0,t)\) and \(B(4,t)\)."
end = "\n" + r"The distance is 4. The correct answer is \(\boxed{C}\)."
assert grade.verify("C", work + end).equivalent is True
assert grade.verify("B", work + end).equivalent is False
assert grade.verify("C", r"I chose \(A(0,t)\)." + end).equivalent is None
```

The final selection supplies the letter. The calculation establishes the role of each point name. VeriMath does not infer which option represents the distance, or whether the reasoning is sound. An ambiguous list, an earlier conflicting selection or a conditional submission can still require review.

### Polynomial filters on finite sets

With the explicit `set` rubric, the 0.4 development branch can test polynomial conditions on the listed values even when it cannot describe all the roots over the reals. For example, no member of `{0,1,2}` has cube 2. The empty result applies only to that finite domain.

```python
from verimath import Verifier

grade = Verifier(answer_type="set")
assert grade.verify("{}", "{x in {0,1,2} | x^3=2}").equivalent is True
assert grade.verify("{0,1}", "{x in {0,1,2} | x^3<2}").equivalent is True
assert grade.verify("{1}", "{x in {0,1,2} | x^3<2}").equivalent is False
assert grade.verify("{pi}", "{x in {pi,sqrt(2),2} | x^2>5}").equivalent is True
assert grade.verify("{1}", "{x in {pi,sqrt(2),1,0} | 0<x<sqrt(2)}").equivalent is True
assert grade.verify("{0,1}", "{x in {0,1,pi} | abs(x^3-2)<pi}").equivalent is True
assert grade.verify("{}", "{x in {0,1} | 1<0<1/x}").equivalent is None
```

VeriMath first tries a sign chart, which can prove membership without constructing large powers. When the chart cannot represent a root or a listed value, it can substitute each member into the condition. This second method accepts rational polynomials, their absolute values and closed exact real constants. It compares polynomial sides using their difference.

Every link in a chain must be supported, even after a false condition. Division by a variable and square roots of variable expressions remain outside this filter. Both methods share the same work, coefficient and time limits. An unresolved sign requires review. The 64-entry limit applies across the expression before duplicate removal.

### Finite sets of ordered solutions

In v0.2.0, use `answer_type="tuple_set"` when the question asks for **every** coordinate solution. For example, `{(1,2),(3,4)}` equals `(3,4), (1,2), (1,2)`. Swapping the coordinates of a member or omitting a member changes the set. The empty set `{}` differs from `{()}`, which contains the empty tuple. Use `(v,)` for one coordinate.

Each tuple uses the existing exact constant grammar. The whole operand may contain up to 64 listed tuples and 64 scalar coordinates, counted before duplicate removal. The ordinary byte, token, depth and work limits also apply. Set-builder predicates, parametric coordinates, tuple assignments and deeper nesting go to review.

The list accepts comma or semicolon separators and an optional final `and`. Matched TeX set braces and boxes around complete tuples are supported. In completion mode, a final declaration can introduce a list with one box per solution. The parser reads the entire list, including the portion outside any single box. A qualified introduction or competing final answer can trigger review. Supply the rubric from the question. [Executable examples, limitations and evidence](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/tuple-sets.md)

### Counting questions

With `answer_type="count"`, `\binom{n}{k}`, `\dbinom{n}{k}` and `\tbinom{n}{k}` count the ways to choose `k` objects from `n`. Both arguments must evaluate to nonnegative integers. The value is zero for `k > n` and one for `k = n` or `k = 0`. A literal coefficient on the same line can multiply the count, as in `4\binom{8}{2}`. Write `(1/2)*\binom{8}{2}` to make a fractional coefficient explicit. Intermediate rational arithmetic is exact. Negative or fractional final values and expressions with free variables stay ungraded.

The ordinary mathematical rubric leaves all three TeX commands ungraded because a vertical pair can also be a column vector. Choose the count rubric from the question. Each multiplication step checks the work budget, deadline and cancellation flag. Symmetry bounds the number of steps by the smaller of `k` and `n−k`. The bit budget also bounds the intermediate coefficients. [Counting examples](python.md#grading-counts)

The count rule also accepts one postfix `!` on a numerical operand. The operand must evaluate to a nonnegative integer. Zero factorial and one factorial equal one. The factorial binds before powers and unary signs, so `3!^2` means 36. Use parentheses for `(3^2)!` or `(3!)!`. Double factorial notation, variable operands and gamma-function extensions are outside this rule. Each multiplication consumes work and checks the integer bit limit. In a completion or a marked final line, put a terminal factorial inside math delimiters or a box so that sentence punctuation is unambiguous. [Factorial examples](python.md#grading-factorials)

### Mixed numbers

Use `mixed_number` for schoolbook answers that allow a whole number followed by a proper fraction. In `-2 1/3` the leading sign applies to the entire value, giving `-7/3`. A mixed numeral must fill the extracted answer on one line. Its three components are unsigned decimal integers with `0 < numerator < denominator`. The whole part may be zero. Separate the whole part from a slash fraction with spaces or tabs. Braced TeX fractions (`\frac`, `\dfrac` and `\tfrac`) may directly follow the whole part. A zero denominator is undefined.

A scalar arithmetic expression that reduces to a rational is also a valid answer. Write an explicit sum or product inside a larger expression. For example, `(2+1/3)*3` evaluates to `7`. An embedded mixed numeral such as `2 1/3 * 3` abstains. The same token, integer-size, depth and work limits apply to both sides.

With `mixed_number` and a numeric rubric, a mixed literal or a rational-valued expression supplies the magnitude. The unit grammar still requires a single suffix and parentheses around arithmetic before that suffix. Use `1 3/4 h` or `105 min`. A slash fraction needs separation before a plain unit, and `1 h 45 min` requires more than one suffix. Unit conversion precedes the tolerance check. A prepared key retains its notation, unit, label policy and tolerance. [Example](python.md#mixed-numbers-with-units-or-a-tolerance)

### Ordered ratios

The declared `ratio` type accepts 2–64 parts separated by `:`, `∶` or `\colon`. Each part is a defined nonnegative rational expression. Parentheses and arithmetic may appear inside a part. A single rational value q denotes the two-part vector (q, 1). Thus 3/5 and 3:5 agree. A vector such as 1:0 is valid. The quotient 1/0 is undefined.

Two nonzero vectors denote the same proportions precisely when they have the same length and one is a positive scalar multiple of the other. Dividing each entry by the first positive entry produces a unique representative, including when leading parts are zero. The arithmetic uses reduced rationals and shares the operand's coefficient, work and time limits. An all-zero vector is inconclusive. Negative or irrational parts are outside this type. A question that accepts arbitrary permutations needs a different rubric. [Worked examples](python.md#grading-ordered-ratios)

**Literal ratio confirmations.** In automatic completion mode, a key such as `2:3` can match `The ratio of the lengths is \(\boxed{2 : 3}\).` Each part must be a positive integer without leading zeros. The verifier checks the exact ordered terms and requires a ratio heading. A bare `2:3`, a clock time and a score do not supply that context. Both `4:6` and `3:2` go to review under this rule. Set `answer_type="ratio"` to compare proportions or prove a difference.

## Multipart integer submissions

On the 0.4 development branch, completion mode can compare a plain comma-separated integer key with one boxed list or a single list of individually boxed integers. The verifier compares every position and retains repeated entries. For example, `3,5,3` agrees with `\boxed{3}, \boxed{5}, \boxed{3}`. A missing value, a different order or an alternative introduced with “or” needs review. Explicit tuple or set rubrics remain the way to specify whether order matters and to prove mismatches.

The grammar allows 2 to 64 signed decimal integers without leading zeros. Write `1, 2` with a space to distinguish the two entries from a possible decimal comma. Compact pairs like `1,2` and possible thousands groups like `1,234,567` stay in review. A final “and” can join boxes. Arbitrary numbered sections, unrelated boxes, attached units and competing answers do not form a list. Strict mode does not infer this format.

## Named scalar assignments

The 0.4 development branch also reads a single final display of boxed assignments, such as `\[\boxed{x=1},\quad \boxed{y=2}\]`. The opening and closing delimiters can occupy separate lines. Keep the assignments together on one line. Each field retains its own name and exact value.

Use `assignments="width,height"` when the question requires both named quantities. The caller supplies the complete list of names independently of the stored answer. A key or submission can list the fields in any order. Write `width=3/2, height=sqrt(2)` or use semicolons. The existing exact scalar grammar applies to each value. A different value in a complete record gives `not_equivalent`. A missing, duplicated or undeclared field, an undefined value, or a reference to another field sends the answer to review. A faulty reference carries `side="expected"`.

For separately boxed values, place each entire scalar directly after its field name and equals sign, as in `\(p=\boxed{1}\) and \(q=\boxed{0}\)`. Use commas, semicolons or the word “and” between fields. In completion mode, put the complete record on one final line, by itself or with a recognized introduction such as “Final:” or “Thus, the coefficients are”. A preceding answer heading can introduce that line. Boxed and unboxed fields cannot be mixed in a record. An earlier visible box, a competing declaration, or an operator outside a field box sends the submission to review. Unlabelled boxes also go to review.

Declare up to 16 distinct, case-sensitive names in a comma-separated string of at most 256 bytes. An ASCII identifier starts with a letter and may continue with letters, digits and underscores, up to 32 bytes. A single supported Greek letter may also be a name. Its Unicode-math command is accepted in an operand. Mathematical keywords and lowercase π are reserved. Use separate questions or another appropriate rubric for units, physical dimensions, multiple solution records, and unordered sets of roots. [Worked examples and limitations](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/assignments.md)

A declared assignment can also use `(x,y)=(3,2)`. The field order on each side of its equals sign determines the name-to-value mapping. A reference may be a semicolon-separated rational linear system, such as `x+y=5; x-y=1`, or a TeX `cases` environment. The engine checks all rows and requires exactly one value for every declared unknown. Use at most eight unknowns and sixteen equations for a system. An inconsistent or rank-deficient reference requires review. Submissions must give solved assignments. [Exact solver, timing and replay](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/named-systems.md)

In automatic grading, the reference and submission can independently give the same ordered names and exact values. An explicit heading such as “the ordered pair `(x,y)` is” can supply the names for a terminal tuple. A bare pair, different names or a different value needs review in this mode. The host's declared assignment schema permits reordering and decisive comparison of different complete records.

### Multipart answers and named points

With `assignments="p,q"`, a submission such as `\boxed{q=2}, \boxed{p=1}` agrees with `p=1,q=2`. Each field must use the same placement of the box, either around its entire assignment or around its value. Each declared name must appear exactly once. Partial records, mixed placements and competing answers require review.

Automatic grading can confirm complete records with two to sixteen distinct, lowercase single-letter labels other than `e`, `i` and `j`. For example, `p=1,q=2` agrees with `\boxed{p=1},\boxed{q=2}`. The written order matters. Changing a name, order or value requires review. Only an author-supplied schema can establish that the record includes all parts the question asks for.

With `answer_type="tuple"`, `P(1,2)` and `P=(1,2)` identify the same point. The two or three coordinates are ordered, so `P(2,1)` is different. The label must be a single uppercase ASCII letter. A standalone completion such as `The coordinates of point P are \boxed{(1,2)}.` supplies the label explicitly. A missing or conflicting name, a dimension change or an unsupported coordinate requires review. Automatic grading leaves a bare finite pair ambiguous between a point and an interval.

In completion mode, a boxed coordinate conclusion can follow a vector calculation. For example, a reflection through the midpoint M can be written as

```text
Given \(P(1,4)\) and \(M(3,3)\).
\[Q=2M-P=(6,6)-(1,4)=(5,2)\]
The coordinates of point \(Q\) are \boxed{(5,2)}.
```

Each equality for Q must evaluate exactly to the boxed coordinates. The calculation supports componentwise addition and subtraction, negation and scalar multiplication. Named operands need earlier, consistent coordinate literals. Missing definitions, incompatible dimensions and contradictory steps require review. A consistent calculation that gives different coordinates from the reference for the same point is a mismatch. The verifier checks the calculation for the named point and does not prove the surrounding geometry. The calculation and its bindings share the answer's token and work limits.

### Two-term expressions in i

The default exact verifier can confirm `3-2i` and `-2*i+3` by comparing both coefficients. This identity holds whether i denotes an indeterminate or the imaginary unit. In completion mode a supported conclusion is `The complex number \(z\) is \(\boxed{3-2i}\).`

Version 0.3.0 requires two nonzero integer terms. The 0.4 development branch also recognizes an explicitly scaled `i` (such as `-15i`) and nonzero rational coefficients written with braced TeX fractions. For example, `\frac{1+3i}{2}` and `\frac{1}{2}+\frac{3}{2}i` agree exactly. Denominators must be positive integers. Ambiguous slash notation like `1/2i`, symbolic denominators and competing conclusions require review.

Changing either coefficient sends the comparison to review. A bare `i` and powers of i also require an explicit interpretation. Use `answer_type="complex"` for complex arithmetic or `variable="i"` for real polynomials in i.

### Single solved parameters

Automatic grading can confirm the same explicit binding on both sides, such as `a=2/3` and `a=4/6`. In completion mode, `The value of \(a\) is \boxed{4/6}.` supplies both the name and the exact value. A bare number, a different name or value, competing assignments or a numbered multipart response requires review against this key. Use an explicit assignment rubric when the task supplies a schema and a wrong value should receive a definitive rejection.

This rule covers single lowercase ASCII letters except `e`, `i`, `j`, `x` and `y`. The usual expression and equation rules still apply to the default variable and the Cartesian output coordinate. The verifier never takes a missing label from the reference.

On the v0.4 development branch, a scalar key checks the number. A named key also needs evidence that the completion assigns that number to the stated parameter. When several keys are allowed, the verifier checks the submitted name once and uses the same evidence for every comparison.

```python
from verimath import Verifier

grade = Verifier(completion=True)
answer = r"The value of \(a\) is \boxed{4/6}."
assert grade.verify("2/3", answer).equivalent is True
assert grade.verify("1/3", answer).equivalent is False
assert grade.verify("b=2/3", answer).equivalent is None
allowed = grade.prepare_any(["b=2/3", "a=2/3"])
index, result = allowed.verify(answer)
assert index == 2 and result.equivalent is True
```

### Parameter ranges and coordinate headings

An unlabelled `(1,2)` can represent a point or an open interval. Supply the answer type from the question. With a tuple rubric the order matters. With an interval rubric the endpoints and their inclusion matter. In completion mode, an explicit conflicting heading such as “the point is” for an interval requires review, even if both numbers match. A range of possible x-coordinates of a point is still a range.

Automatic grading can confirm two explicitly named real bounds on the same parameter, using the single-letter names listed above. For example, `1 < a <= 3`, `3 >= a > 1` and `a ∈ (1,3]` describe the same set. An equality requires exact agreement at both endpoints. A different variable or changed endpoint requires review. To reject unequal real solution sets, explicitly set `variable="a"`.

A boxed interval can also carry its own subject. The following completion matches `m < 5`.

```text
\[5-m>0 \implies m<5\]
The range of \(m\) is \boxed{(-\infty,5)}.
```

After a derivation, this rule requires the final solved bound and the boxed interval to agree. The parameter must be isolated, and both bounds of a chain must point in the same direction. The verifier checks the stated solution set. It does not certify every preceding algebraic manipulation. A bare finite pair in the key stays ambiguous even when the submission calls it an interval. See the [optional OpenR1 question setting](openr1.md#coordinate-and-interval-requests).

## Absolute error

`Verifier(abs_tol="0.01")` selects numerical grading with an explicit error bound. The question supplies a reference $r$ and a nonnegative tolerance $t$ in the same units as the submitted value $v$. The result is `equivalent` exactly when $|v-r| \le t$. In this mode that status means the answer met the rubric. For positive tolerances the acceptance relation need not be transitive. Both endpoints count, including when the reference is negative or zero. A zero tolerance requires exact equality.

Bounds are ASCII decimal strings of at most 256 bytes. Digits may follow a decimal point, including in a leading-point form such as `.001`. A bound must fit the configured coefficient bit limit.

The verifier also accepts numerical expressions that reduce to supported exact constants with π or square roots. Variables, predicates and collections fall outside this mode. The verifier subtracts like symbolic terms before applying the bound. A rational difference uses an exact inclusive comparison, so common irrational terms cancel even on an endpoint.

For a nonrational difference it encloses each monomial between integers on a grid with spacing $2^{-p}$. Integer square roots bound the radical. A certified binary prefix encloses π through 256 bits. Finer grids use Machin’s identity $π=16\arctan(1/5)-4\arctan(1/239)$ with alternating-series remainder bounds. Products, negative powers, signed coefficients and sums round their interval endpoints outward. A wholly contained interval passes. An interval disjoint from the closed tolerance band fails. A partial overlap triggers refinement, doubling the precision from at most 32 fractional bits up to the configured `bits` limit. Unresolved comparisons at that limit return `resource_limit_exceeded`. Each series term, symbolic term and power step checks the work and time budget. [Arctangent series](https://dlmf.nist.gov/4.24.E3) · [Field checks and boundary cases](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/certified-tolerance.md)

Supply the tolerance from the question or grading configuration. The engine compares against the supplied key and never infers a precision or unit from the number of printed digits. Rounding to a given number of decimal places and relative or percentage error use different acceptance rules. Prepared answers compare only when both specify the same numeric tolerance after normalization. [Python examples](python.md#grading-with-an-absolute-tolerance)

## Exact square-root constants

The verifier accepts the principal real square root of a nonnegative rational constant using `sqrt(8)` or `\sqrt{8}`. It represents sums as rational coefficients of square roots of distinct positive square-free integers. Key 1 denotes the rational part. These basis elements are linearly independent over the rationals, so coefficient equality decides scalar identity. A result whose irrational coefficients cancel enters the usual rational polynomial path. [Carr and O’Sullivan, On the Linear Independence of Roots](https://arxiv.org/abs/math/0703522)

Addition, subtraction, multiplication and nonnegative integer powers operate on this basis. A denominator with one or two nonzero basis terms can be inverted exactly by rationalization. A literal coefficient may precede a root, as in `3\sqrt{2}`. After a slash, write an explicit multiplication or parenthesize the intended denominator. A negative radicand is undefined in the real domain. In v0.1.1, variable radicands, irrational radicands, irrational coefficients in polynomials and irrational interval endpoints are outside the fragment.

VeriMath v0.2.0 also accepts a braced TeX fraction followed on the same line by a square root. For example, `\frac{5}{4}\sqrt{3}` means `(5/4)*sqrt(3)`. The closing denominator brace establishes the product boundary. A preceding ungrouped slash, a line break before the root, an undefined operand or a resource limit still prevents a mathematical decision. [Field evaluation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/radicals.md#fractional-coefficients-on-square-roots)

Each reduced numerator and denominator passed to radical factorization must fit an unsigned 32-bit integer. Trial division charges the work budget. A normalized sum contains at most 32 basis terms, each with a square-free key fitting an unsigned 64-bit integer. Exceeding any of these bounds produces a resource-limit result.

### Grouped constants and powered roots

On the v0.4 development branch, a signed integer may multiply a parenthesized expression containing a radical or π. It can also multiply a parenthesized TeX fraction with unsigned integer components when the group carries its own exponent. The exponent acts on the group first. Keep the coefficient and opening parenthesis on one line. Use an explicit multiplication sign after a slash or a decimal coefficient. `2(1/2)` and `2(\frac{1}{2})` still require review.

```python
from verimath import verify

assert verify("3*sqrt(2)+3", r"3(\sqrt{2}+1)").equivalent is True
assert verify("9/2*sqrt(3/2)", r"2(\frac{3}{2})^{5/2}").equivalent is True
assert verify("1048576", "sqrt((-2)^40)").equivalent is True
assert verify("524288*sqrt(2)", r"\sqrt{2^{39}}").equivalent is True
assert verify("1", "sqrt(4294967296)").status == "resource_limit_exceeded"
```

For an explicit real square root of a complete rational power, the verifier evaluates the original power under the configured limits. If the resulting positive fraction exceeds the factorization bound, an even exponent permits an exact nonnegative rational square root. For an odd exponent of magnitude `n`, it recovers a positive rational `r`, checks `r^n` against the entire radicand and verifies that dividing by `r` leaves a rational square. Only `r` enters factorization. Negative exponents use the reciprocal base.

This rule applies to an integer exponent on a number, a grouped rational calculation or a TeX fraction. Extra terms outside the power, large bare radicands, variables and complex roots cannot use it. A zero denominator or negative real radicand still prevents a decision.

### Principal roots of quadratic surds

On `development/v0.4`, a square root can contain a rational number and one rational multiple of a square root. For example, `sqrt(5+2*sqrt(6))` equals `sqrt(3)+sqrt(2)`. With subtraction, `sqrt(5-2*sqrt(6))` equals `sqrt(3)-sqrt(2)`. Reversing the terms in that difference gives the wrong sign.

For `sqrt(a+c*sqrt(d))`, the verifier tests whether `a²-c²d` is a nonnegative rational square. When the radicand is nonnegative and this test succeeds, the two new radicands are half the sum and half the difference of `a` and that rational square root. The larger root comes first. The sign of `c` chooses addition or subtraction, keeping the result nonnegative. The same bit, factoring and work limits apply to intermediate values.

A negative radicand has no real square root. When a nonnegative radicand cannot be reduced this way, the verifier can still compare some closed scalar expressions exactly.

### Comparing real roots by sign and square

The expressions `sqrt(1+sqrt(2))` and `1/sqrt(sqrt(2)-1)` have the same positive sign and square. The squares agree because `(1+sqrt(2))*(sqrt(2)-1) = 1`. Negating either expression changes its value while preserving its square.

```python
from verimath import Verifier

grade = Verifier()
root = grade.prepare("sqrt(1+sqrt(2))")
assert root.verify("1/sqrt(sqrt(2)-1)").equivalent is True
assert root.verify("-sqrt(1+sqrt(2))").equivalent is False
assert root.verify("sqrt(1-sqrt(2))").equivalent is None
assert grade.verify("sqrt(pi)", "pi/sqrt(pi)").equivalent is True
assert grade.verify("sqrt(3)", "sqrt(1+sqrt(2))+1").equivalent is None
```

On `development/v0.4`, the default verifier first proves the radicand nonnegative. Products, quotients and integer powers carry the sign and exact square forward. Zero has one sign, and division requires a nonzero divisor. A comparison with an ordinary constant checks its sign and computes its square under the same limits.

Use a single line of numerical arithmetic with supported radicals, fractions and π. This rule excludes variables, even if they cancel, as well as units, collections, equations, tolerances and functions applied to an unreduced root. Sums of unreduced roots and further nesting around one also require review. Normalizing a formal polynomial such as `x^0` or `0^0` to a constant does not supply evidence for a real square-root comparison. An uncertain sign, an undefined operation or a resource limit prevents a decision.

## Exact fourth roots

Use `\sqrt[4]{12}` for the nonnegative real fourth root. It equals `sqrt(2*sqrt(3))`. An explicit index 2 uses the square-root rule. Square roots can now also take one rational multiple of a square root as their argument. This supports `sqrt(sqrt(2))`. A negative real radicand returns `inconclusive`, including when the surrounding expression multiplies it by zero. The engine abstains on unimplemented root indices, sums of unreduced roots, variable radicands and endpoints with a remaining fourth-root term.

In expressions containing only square roots, fourth roots and π, each basis term has the form `q * π^k * sqrt(d) * fourth_root(f)`, with square-free positive integers `d` and `f`. For each prime, membership in `d` contributes two quarters to its exponent and membership in `f` contributes one. Distinct pairs therefore give distinct exponent vectors modulo integers. Their ratios are irrational by unique prime factorization. The linear independence of pairwise rationally independent real fourth roots makes exact coefficient comparison possible. Integer powers of π add a separate transcendental factor. [Carr and O’Sullivan, On the Linear Independence of Roots](https://arxiv.org/abs/math/0703522)

Products combine like prime factors exactly. A denominator with up to two radical terms sharing the same power of π can be rationalized within the resource limits. Absolute-tolerance grading encloses each positive fourth root between dyadic rational bounds using an integer fourth root. The existing work, term and bit limits apply, and both square-free keys must fit in 64 bits. [Worked examples, measurements and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/radicals.md#principal-fourth-roots)

## Real cube roots and rational powers

Use `cbrt(-16/27)` or `\sqrt[3]{-16/27}` for the signed real cube root. Both equal `-2*cbrt(2)/3`. Cubing is strictly increasing on the reals, including at zero. The radicand must simplify to a rational value within the same 32-bit numerator and denominator bounds as square roots.

Write a fraction exponent inside parentheses or braces, as in `(-8)^(-1/3)` or `2^{\frac{1}{3}}`. Its numerator may be signed and its denominator must be a positive integer. VeriMath reduces the fraction first. Reduced denominators 2, 3 and 4 select the corresponding real root, followed by an integer power. Denominator 1 uses the existing integer-power rule. For example, `(-8)^(2/6)` is −2, `(-8)^(2/3)` is 4, and `8^1/3` is 8/3. An even root of a negative rational, a zero denominator, and a negative power of zero are undefined. On `development/v0.4`, the reduced exponent `1/2` can also denote a [principal square root in a real predicate](#principal-square-roots-in-real-predicates). The default verifier can also compare [positive odd half-integer powers](#signed-square-roots-and-absolute-values) of a polynomial. Other variable-dependent fractional powers and unsupported indices go to review. Decimal exponents also go to review.

An additional factor `cbrt(u/v)` uses coprime square-free positive integers. Each prime has cubic exponent −1, 0 or 1 modulo three. Combined with the square and fourth roots above, distinct keys have distinct prime exponents modulo integers because 3 and 4 are coprime. Their positive radical factors are real twelfth roots of rationals with pairwise irrational ratios. Coefficient comparison therefore decides exact equality. A two-term divisor is reduced with `(A+B)(A²−AB+B²)=A³+B³` before the existing division rules apply. For tolerance grading, integer cube roots bound the positive factor on the same dyadic grid as the square roots. [Independence theorem](https://arxiv.org/abs/math/0703522) · [Worked examples and benchmark](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/radicals.md#signed-cube-roots-and-rational-powers)

### Higher real roots

On `development/v0.4`, sixth and twelfth roots of rational numbers use the same exact arithmetic. For example, `\sqrt[6]{3}` equals `sqrt(3)/cbrt(3)`, and `2^(1/12)` equals `cbrt(2)/\sqrt[4]{2}`. Both sides of each identity are positive and their sixth or twelfth powers agree.

For a rational radicand, VeriMath also checks whether an index from 5 through 128 reduces to the supported roots. For instance, `(-32)^(1/5)` equals −2 and `\sqrt[8]{4}` equals `\sqrt[4]{2}`. The fifth root of 2 requires review. An even root of a negative real number is undefined, and the complex rubric does not use signed real roots for negative inputs.

For each prime in the reduced radicand, divide its signed exponent by the root index. Each resulting denominator must divide 12. This lets VeriMath combine the square, cube and fourth roots described above. The numerator magnitude and denominator of the radicand must each fit in 32 bits. Factorization uses the same work budget as other radicals. A real interval boundary still needs to reduce to a rational or a supported quadratic surd.

In a completion, box the whole result. In “Apply the sixth root to `\boxed{64}`”, the box marks the input to the operation. “The sixth root is `\boxed{2}`” supplies the result.

## Exact powers of π

<span id="exact-powers-of"></span>

The verifier accepts `pi`, `π` and `\pi` in exact scalar answers and in declared tuple or set entries. In v0.1.1 it represents a constant as a finite sum of terms `q * π^k * sqrt(d)`, with rational `q`, integer `k` and positive square-free `d`. Distinct powers of π are linearly independent over the algebraic numbers by the transcendence of π. Within each power, square-free radical coefficients have the independence described above. This makes equality of the normalized coefficients an exact test. [Lindemann, Ueber die Zahl π](https://doi.org/10.1007/BF01446522)

On `development/v0.4`, a principal square root can remove a common even power of π. Because π is positive, `sqrt(c*pi^(2*k))` equals `sqrt(c)*pi^k` for an integer `k` and a supported nonnegative constant `c`. For example, `sqrt((3-2*sqrt(2))/pi^2)` equals `(sqrt(2)-1)/pi`. The degree limit applies before the exponent is halved. With odd or mixed powers, the default scalar verifier can sometimes [compare the sign and square](#comparing-real-roots-by-sign-and-square) directly. For example, `sqrt(pi)` equals `pi/sqrt(pi)`.

The absolute value of every power is bounded by the verifier's degree limit. The 32-term cap applies across the entire constant. A divisor may contain one or two nonzero radical terms sharing the same power of π. For example, `1/(pi*(1+sqrt(2)))` reduces to `(sqrt(2)-1)/pi`. A zero divisor yields an inconclusive result. Multiple powers in a divisor, π-valued interval endpoints and nonrational variable coefficients are outside this fragment.

Write `2π`, `\frac{3}{2}\pi` or an explicit product. A slash followed by juxtaposition requires parentheses or an explicit multiplication sign. `1/(2π)` and `(1/2)*pi` have different values. A decimal approximation to π compares unequal under exact grading.

## Periodic solution sets

Use `answer_type="periodic"` when the question asks for all members of one or more discrete periodic families. Each family names an integer index, for example `{2k+1 | k∈ℤ}`. Renaming or shifting the index preserves the set. A union can cover a period in several parts. An omitted integer declaration, a restricted index or a nonlinear formula goes to review. [Supported grammar, proof and resource limits](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/periodic.md)

### Mixed rational and π periods

On `development/v0.4`, the offset and step of a periodic family can each have the form `a + bπ`, where both coefficients are rational. Families in a union can have different steps. The integer index still ranges over all integers.

```python
from verimath import Verifier

grade = Verifier(answer_type="periodic")
all_terms = "{1+(2+pi)*k | k in Z}"
shifted = "{3+pi+(2+pi)*m | m in Z}"
even = "{1+(4+2*pi)*j | j in Z}"
odd = "{3+pi+(4+2*pi)*n | n in Z}"

assert grade.verify(all_terms, shifted).equivalent is True
assert grade.verify(all_terms, even + " ∪ " + odd).equivalent is True
assert grade.verify(all_terms, even).equivalent is False
assert grade.verify(all_terms, "{1+(2+pi)*k | k>=0}").equivalent is None
```

Because π is irrational, each term has a unique pair of rational coefficients. These pairs lie on a line. On that line VeriMath compares repeating sets of rational values. A missing class repeats infinitely often, so a finite number of crossings by other lines cannot make up the difference.

The existing 32-family input cap, coefficient and work limits apply. A comparison enumerates at most 4,096 residues per operand across all lines when simpler equality or containment proofs do not suffice. A zero step, residual nonlinear dependence on the index, higher powers of π in the normalized family or a denominator depending on the index or π requires review. Declare the integer index in each family.

## Explicit angle measures

The default verifier compares two explicitly labelled angle measures in exact radians. It accepts `90°` against `π/2 rad` and distinguishes `0°` from `360°`. Whole turns count. With a unit on only one side the result is inconclusive. A question that specifies the scale for bare numbers can use a declared `unit` such as `deg`.

Use `°`, TeX `^\circ` or `^{\circ}`, `deg`, `rad`, or the singular or plural unit name. For a compound expression, make the magnitude explicit with parentheses, as in `(15+15)°`. A boxed value may have its unit inside or directly outside the box. An operation applied to the box, such as “the supplement of” the boxed angle, goes to review. [Labelled examples, source-question audit and benchmarks](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/marked-angles.md)

## Exact trigonometric angles

VeriMath evaluates real sine, cosine and tangent at integer multiples of π/12. For example, `sin(pi/12)` equals `(sqrt(6)-sqrt(2))/4` and `\cos 120^{\circ}` equals `-1/2`. Positive and negative angles may span multiple turns. The result uses the same exact rational and radical arithmetic as other scalars. Tangent at an odd multiple of π/2 returns `inconclusive`, even inside `0*tan(90°)`.

Use parentheses or TeX braces for a radian expression, including sized parentheses such as `\sin\left(\frac{\pi}{6}\right)`. A signed decimal degree literal may carry `°`, `^\circ` or `^{\circ}`. An unmarked number in parentheses denotes radians, so `sin(30)` abstains. Degree expressions combining multiple terms, variable-dependent arguments, arbitrary radian constants and `\sin^{-1}` are outside this fragment.

Use `arcsin`, `arccos` and `arctan` for principal angles in radians. The first two require arguments in [−1, 1]. For example, `arcsin(1/sqrt(10))` equals `arctan(1/3)`, and adding `2pi` to either gives a different scalar answer. The verifier can also apply a direct trig function to a supported inverse angle when its exact result is representable. [Branch conventions, unsupported cases and validation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/inverse-trig.md)

The ungrouped TeX forms `\sin\pi`, `\sin\frac{\pi}{6}` and `\sin 30^\circ` have a bounded argument. Group the argument before applying an exponent or adjoining another factor, as in `sin(pi/6)^2` and `sin(pi/6)*2`. The extractor withholds credit when only the argument is boxed. [Evidence and reproducible comparison](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/trig.md)

## Single-choice answers

**Conclusions after calculations.** For a declared choice alphabet, `The roots are \(1\) and \(4\), corresponding to option \(\boxed{B}\).` selects B. In `The condition is sufficient but not necessary. The correct answer is \(\boxed{C}\).`, the negation belongs to the mathematical claim. A negated selection, an earlier competing label or an incomplete calculation still requires review. Label agreement alone cannot establish that the question has a unique correct option.

A completed result such as “The simplified expression is `\(x+2\)`, which corresponds to option `\(\boxed{B}\)`” submits B. A dangling operator or unmatched bracket in that calculation can leave the selection ungraded. The verifier checks the submitted label against the key. It does not prove the preceding calculation or infer a choice from a scalar value.

In v0.2.0, a single-choice question can end with an explicit boxed label after “the correct statement is”, “the correct conclusion is” or “the correct proposition is”. An earlier visible label or qualified introduction can make this wording ambiguous. A different earlier labelled assertion also sends a later final selection to review. [Examples and nine independently checked source questions](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/statement-choices.md)

With a declared choice alphabet, completion mode reads a marked choice such as `Answer B`, `Answer is (B).`, `Answer : B`, `Answer = B`, `Answer: Option B` or `The correct choice is B.`. The words are case-insensitive and the submitted label must be uppercase. A filled record earlier in the final text sends a later declaration to review, even if it repeats the same letter. An explicit introduction such as `For example:` or `Do not use the next answer.` also sends the following choice to review. A terminal line containing only `B` or `Option B` after unmarked working cannot establish a final declaration. [AQuA and OpenR1 results](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/choice-records.md)

In completion mode, an earlier explicit answer in prose counts when checking for multiple declarations. For example, `I checked. The correct answer is A.` followed by `Final answer: B` is inconclusive. A period, exclamation mark, question mark or semicolon followed by horizontal whitespace can introduce the earlier plain or bold declaration. That whitespace can be a nonbreaking or other Unicode space. An ideographic full stop or a fullwidth period, exclamation mark, question mark or semicolon can also start a declaration in the answer history, including without a following space. This history check also applies to mathematical answers. A filled declaration can repeat the same answer and still send the response to review. The final-line protocol continues to grade its own marker.

A terminal choice declaration can follow a calculation on the same line, as in `The sum is 4. Therefore, the correct answer is (B).` The preceding text must end in a digit or closing TeX math delimiter and a period. The declaration needs a conclusion word (`Therefore,`, `Thus,`, `Hence,` or `So,`) and one of the plain answer introductions below. A reference to an option label earlier on that line, a qualified introduction, or an unfinished preceding passage can leave the response ungraded. A unique box can enclose the submitted letter. [Controls and measurements](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/answer-headings.md#inline-declarations-in-rc37)

A caller may declare the finite set of allowed uppercase ASCII labels for a single-selection question. An admissible answer denotes one member of that set. Equality compares label identity. The order of the declaration carries no meaning. Comparing prepared references requires the same set. Unknown labels and selections containing more than one letter are ungraded. The verifier has no mapping from letters to option text, ordinal positions or numerical values.

Strict mode accepts a complete label such as `C`, `(C)`, or `\text{(C)}`. One text wrapper (`\text`, `\textbf` or `\mathrm`), one pair of parentheses inside it, and a final period after the label are optional. The usual math delimiters and outer box may enclose the answer. Token and depth limits apply to label punctuation and text wrappers. All inputs share the usual byte, work, cancellation and timeout checks.

Completion mode also accepts an explicit final answer line, such as `Final answer: C` or `The correct answer is (C)`. The accepted introductions are `Final:`, `Answer:`, `Final answer:`, `The answer is`, `The correct answer is`, `The final answer is`, `My answer is` and `My final answer is`, ignoring ASCII case. They may follow `Therefore,`, `Thus,`, `Hence,` or `So,`. A single terminal box may stand on its own line or follow one of these introductions. A closed leading reasoning block is skipped. Multiple final boxes, conflicting declaration lines and a letter boxed inside arbitrary prose are ungraded. This convention relies on the producer designating a single final selection.

## Physical quantities

A signed decimal coefficient followed by a multiplication sign, a literal ten and an integer power can supply a single magnitude. For example, `−1.5 × 10^(-3) m` equals −1.5 millimeters. Other products can be grouped before their unit.

Use a declared unit to grade a single supported numerical magnitude. A bare key uses the declared unit. A submitted bare number uses it too unless the rubric sets `require_unit=True`. Conversion multiplies by the exact ratio of the source and target scales before comparison. The optional absolute error is expressed in the declared unit. For example, `0.01` minute permits exactly `0.6` second of error, including the boundary.

| Dimension | Accepted symbols | Scale relationships |
| --- | --- | --- |
| Time | `ms`, `s`, `min`, `h`, `d` | 1 s = 1000 ms, 1 min = 60 s, 1 h = 60 min, 1 d = 24 h |
| Length | `µm` or `μm`, `mm`, `cm`, `dm`, `m`, `km` | 1 mm = 1000 µm, 1 dm = 10 cm, 1 m = 100 cm, 1 km = 1000 m |
| Speed | A supported length per supported time, such as `m/s`, `km/h` or `meters per second` | 1 m/s = 18/5 km/h |
| Area | `µm²` or `μm²`, `mm²`, `cm²`, `dm²`, `m²`, `km²` | 1 cm² = 100 mm², 1 m² = 10,000 cm², 1 km² = 1,000,000 m² |
| Mass | `mg`, `g`, `kg` | 1 g = 1000 mg, 1 kg = 1000 g |
| Volume | `mL` or `ml`, `L` or `l`. The verifier also accepts `µm³` or `μm³`, `mm³`, `cm³`, `dm³`, `m³`, `km³` | 1 mL = 1 cm³, 1 L = 1 dm³ = 1000 mL, 1 m³ = 1000 L |
| Plane angle | `deg`, `°`, `rad` | 180° = π rad |

Degree labels include `degree`, `degrees`, `^\circ` and `^{\circ}`. Radian labels include `radian` and `radians`. Conversion multiplies a degree value by π/180 or a radian value by 180/π, using exact constant arithmetic and the existing degree, coefficient and work budgets. Angle measures keep their sign and winding. A difference of 360° is one full turn. An absolute tolerance uses the configured angle unit. [NIST definition of the degree](https://www.nist.gov/pml/special-publication-330/sp-330-section-4) · [Examples](python.md#grading-angles)

Lowercase singular and plural English names work, including *metre* and *litre* spellings. Unit symbols are case sensitive. [NIST metric prefixes](https://www.nist.gov/pml/owm/metric-si-prefixes) · [NIST units accepted for use with SI](https://www.nist.gov/pml/special-publication-330/sp-330-section-4)

For a speed, the slash belongs to the suffix: `3/4 m/s` denotes three quarters of a metre per second. A single TeX unit label such as `\mathrm{km/h}` also works. Acceleration, pace, imperial units and general unit algebra are outside this grammar. [Examples and field evaluation](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/metric-speeds.md)

Area labels accept a supported metric length with `²`, `^2` or `^{2}`, or a name such as `square centimeters`. TeX may put the exponent after the unit command, as in `\mathrm{cm}^{2}`. Squaring the exact linear scale gives the conversion factor. With ordinary algebra and the variable `m`, `m^2` still denotes a polynomial. [NIST area units](https://www.nist.gov/pml/owm/metric-si/si-units-area)

The verifier applies the cube of the linear scale for labels such as `cm³`, `cm^3`, `\mathrm{cm}^{3}` and `cubic centimetres`. A decimal coefficient can multiply π in a quantity such as `2π cm³` or `2 * pi cm³`. A separate trailing math span can contain a single unit, as in `\(\boxed{2\pi}\) \(\text{cm}^3\)`. [BIPM definition of the litre](https://www.bipm.org/en/committees/cg/cgpm/12-1964/resolution-6) · [Volume examples](python.md#grading-volumes)

Put one label after the magnitude, inside the final box or directly after it. A label may be plain text or enclosed in `\text{...}` or `\mathrm{...}`. Write a space in a slash fraction such as `3/4 h`, or use `\frac{3}{4}\,\mathrm{h}`. Group arithmetic before appending a unit, as in `(1 - 1/4) h`. Adjacent quantities such as `1 h 30 min`, unsupported rates, other unit powers and unknown labels are outside this grammar. See [arithmetic with physical quantities](#arithmetic-with-physical-quantities) for expressions with explicit operators. A unit rubric selects the quantity domain. In v0.2.0, the automatic rubric also accepts marked angles and pairs of explicitly labelled percentages. For example, `12.5%` and `12.50 percent` agree. A percentage paired with a bare number goes to review. [Extraction, scale and exactness](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/marked-percentages.md)

In v0.2.0, automatic grading also recognizes explicitly written lengths, areas, volumes, durations, masses and speeds. Both operands must identify their units. Write `1 meter` and `100 centimeters`, or use upright TeX such as `100\,\mathrm{cm}`. The parser keeps free symbols such as `m` ambiguous in `6m`. Equal quantities after exact conversion receive credit. A different quantity or a missing unit goes to review. Supply `unit` and any required `abs_tol` to grade differences under a specified scale and precision. [Checks and source examples](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/measured-quantities.md)

The verifier also supports two scales for dimensionless answers. With `unit="ratio"`, an unlabelled number is a ratio. With `unit="percent"` or `unit="%"`, an unlabelled number counts hundredths. The labels `%`, `\%`, `％` and `percent` all denote one hundredth, and `ratio` denotes one. The same scale applies to a bare key, a bare submission and the absolute tolerance. The quantity grammar accepts a single suffix on a magnitude and uses exact rational conversion before comparison. A bare number's size carries no information about its scale. A percent increase, a relative-error tolerance and an absolute difference in percentage points are distinct rubrics. [Examples](python.md#grading-percentages-and-ratios)

A well-formed submission of a different physical dimension receives `not_equivalent`, including for zero. A key of the wrong dimension produces an expected-side error. Omitting a required label produces an actual-side `inconclusive` result and a byte offset immediately after the magnitude. Prepared comparisons use the same declared unit, tolerance and label policy. [Python examples](python.md#grading-physical-quantities)

### Arithmetic with physical quantities

On `development/v0.4`, set a physical `unit` to check calculations in which every number has its own unit. VeriMath converts scales exactly and tracks powers of length, time and mass. Adding or subtracting requires matching dimensions, even for zero. Products and quotients can change the dimension.

```python
from verimath import Verifier

speed = Verifier(unit="km/h", require_unit=True).prepare("6")
assert speed.verify("1 km / 10 min").equivalent is True
assert speed.verify("1 km / 12 min").equivalent is False
assert speed.verify("1 km / (1 min - 60 s)").equivalent is None

area = Verifier(unit="m²")
assert area.verify("0.6", "2 m * 30 cm").equivalent is True
assert area.verify("0", "0 m + 0 m²").equivalent is None
```

- Write an integer, terminating decimal or fraction followed by a space and a unit, as in `1/2 h + 30 min`. Upright TeX labels such as `2\,\mathrm{m}` also work. Use a separate operator between quantities. Adjacency such as `1 h 30 min` remains ambiguous.
- Use `+`, a spaced `-`, `*`, `×` or `/`. Multiplication and division bind more tightly than addition and subtraction. Group a negative operand, a rate divisor or a chain mixing products and quotients. Write `1 m / (2 m/s)` or `(1 km / 10 min) * 5 min`.
- In a completion, keep the expression on one line, either alone or under a neutral final answer heading. Put all labels inside the box when using one. An external label cannot fill in a missing unit.
- Every intermediate must be defined. VeriMath applies the absolute tolerance once, in the declared unit, after checking the full expression. A calculation with incompatible dimensions, a zero divisor or a result outside the requested dimension requires review. A single labelled quantity of the wrong dimension still establishes a difference.
- The limit is 64 labelled quantities. Each intermediate dimension exponent must lie between −8 and 8. The usual syntax, work and coefficient limits apply throughout. Automatic grading, angles, percentages and mixed-number rubrics keep their separate rules.

### Distances between named points

On `development/v0.4`, a completion can state one distance between two distinct uppercase point names. Use a standalone heading such as `The distance from A to B is` with a boxed result. Each label may have its own inline math delimiters.

```python
from verimath import Verifier

grade = Verifier(completion=True).prepare("3 meters")
answer = r"The distance between points \(A\) and \(B\) is \boxed{300 centimeters}."
assert grade.verify(answer).equivalent is True
assert grade.verify(answer.replace("300", "301")).equivalent is None
assert grade.verify("The distance from A to B is 4 meters.\n" + answer).equivalent is None
```

A distance must be nonnegative. Two names may denote coincident points, so zero is valid. A separate endpoint claim can also make a generic final answer ambiguous, even with a declared unit. Use `unit="m"` to grade a difference on a specified scale. Automatic grading still requires explicit unit labels and can only confirm equal lengths.

### Earlier percentage calculations

When a completion or marked final line includes an earlier percentage display, each supported value in the display must agree exactly with the submission. A bare number in an equality with a percent sign denotes its ordinary mathematical value. For example, `7/20 = 35%` and `0.35 × 100% = 35%` hold. In `0.35 × 100 = 35%`, the left side is 35 and the right side is 0.35. The verifier sends that response to review even if its final box matches the key.

```python
from verimath import Verifier

grade = Verifier(completion=True)
answer = "\n" + r"Final answer: \boxed{35\%}"
verified = r"\[7/20 = 35\%\]" + answer
assert grade.verify("35%", verified).equivalent is True
assert grade.verify("36%", verified).equivalent is False
conflict = r"\[35\% = 36\% = 35\%\]" + answer
assert grade.verify("35%", conflict).equivalent is None
```

The final answer keeps the question’s scale. An explicit `abs_tol` can affect the comparison to the key. It never reconciles two conflicting claims in the response. Complete marked displays and simple statements about rates can confirm a submission. A switch from an increase to a decrease, or from a monthly rate to an annual one, requires review even when both numbers match. An intervening explanation such as `We simplify.` preserves the preceding quantity’s name. A given input such as `Given a rate of 12%` is a premise. The same sentence may describe a calculation method, but it cannot hide another conclusion. Alternatives, percentage points, ambiguous scales and unsupported claims can require review. This checks agreement between reported values and does not certify the entire derivation.

Up to eight earlier claims of at most 512 bytes each can be checked, with at most eight terms per equality chain. They share the submission’s token and work limits.

## Exact matrices

An explicit TeX `pmatrix` or `bmatrix` denotes a rectangular matrix of exact real constants. Columns use `&` and rows use `\\`. For example, `\begin{pmatrix}1&2\\3&4\end{pmatrix}` has two rows and two columns. Addition and subtraction require equal dimensions. Products use the written order and require matching inner dimensions. Use `*`, `\times`, `\cdot` or adjacent matrix literals on one line. Parentheses can group matrix expressions. The parser permits at most 64 input entries per operand and 64 entries in each computed matrix. Scalar and parser budgets also apply.

On the v0.4 development branch, transpose uses postfix `^T`, `^{T}`, `^\top` or `^{\top}`. It exchanges rows and columns of any supported rectangular matrix. A postfix binds to the immediately preceding matrix literal or grouped matrix expression, before a product or sum. Group a whole product before transposing it, and group an already transposed expression before applying another postfix.

Square matrices also support explicit signed integer postfix powers. The zeroth power of a defined square matrix is its identity, and positive powers use exact repeated squaring. Negative powers require a nonsingular matrix whose entries evaluate to rational numbers. The verifier reduces the augmented matrix by exact rational row operations and raises the inverse to the requested magnitude. Singular matrices, negative powers of nonrational matrices, powers of nonsquare matrices, fractional exponents and calculated exponent expressions require review. The power magnitude has the ordinary 32-bit ceiling, and the existing coefficient, degree and work limits govern all intermediate arithmetic.

For a scalar result, use the automatic rubric with a whole call to `det`, `\det`, `trace` or `tr`. The argument must be a complete, parenthesized square matrix expression. For example, `det(\begin{pmatrix}1&2\\3&4\end{pmatrix})` equals `-2` and the corresponding trace equals 5. Determinants use exact cofactor expansion with a shared table of at most 256 minors. This works with supported radicals and can prove a determinant is zero even when the matrix has no inverse. Use a standalone expression or a single final heading in completion mode.

Use `answer_type="matrix"` for entrywise equality, including dimensions. Automatic grading accepts equal matrices and sends unequal matrices to review, since different matrices can encode valid bases or parametrizations. Scalars, tuple notation, determinants, symbolic entries and incomplete rows do not establish matrix equality. [Labelled examples and independent replay](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/matrices.md)

### Exact real vector operations

Use `dot`, `norm`, `squared_norm` or `cross` as the complete expression on either side of a comparison. The call identifies its operands as vectors. A bare pair such as `(3,4)` stays ambiguous in automatic mode.

```python
from verimath import Verifier

v = Verifier()
assert v.verify("11", "dot((1,2),(3,4))").equivalent is True
assert v.verify("5*pi", "norm((3*pi,4*pi))").equivalent is True
assert v.verify("13", "squared_norm((1,2,3))").equivalent is False
assert v.verify("0", "dot((1,2),(3,))").equivalent is None

vectors = Verifier(answer_type="tuple")
assert vectors.verify("(0,0,1)", "cross((1,0,0),(0,1,0))").equivalent is True
assert vectors.verify("(0,0,1)", "cross((0,1,0),(1,0,0))").equivalent is False
```

Each operand must be a nonempty tuple of exact real constants or a matrix expression that evaluates to one row or one column. Write a single coordinate as `(value,)`. The dot product requires equal dimensions and accepts any combination of these representations. The squared Euclidean norm sums the squares of the coordinates. The norm takes the nonnegative square root when it can be represented exactly. All three use automatic scalar grading.

The three-dimensional cross product follows the right-hand rule. Both operands must use the same representation, either two tuples, two rows or two columns. The result keeps that representation. Use `answer_type="tuple"` or `answer_type="matrix"` to grade unequal results definitively. Automatic mode sends unequal structured values to review.

The limit is 64 source entries in total, including all matrices in both operands. The usual token, depth and arithmetic limits also apply. Nested vector calls, symbolic entries, ambiguous digit grouping, unsupported roots, units and dimension errors require review. In completion mode, use a standalone result, a neutral final heading or a matching heading such as `The dot product is`.
