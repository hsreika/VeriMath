# Your first comparison

Install the canonical package with `python -m pip install verimath`. The Python function and the CLI expose the same three-way decision.

~~~python
from verimath import verify

assert verify("1/2", "0.5").equivalent is True
assert verify("x < 2", "x <= 2").equivalent is False
assert verify("1", "x/x").equivalent is None
~~~

The first pair denotes the same rational number. In the second pair, substituting two distinguishes the predicates. In the last pair, the submitted expression is undefined at zero. The default comparison sends it to review. A declared rational-function rubric can compare both the algebraic value and its domain.

~~~math
\frac{1}{2}=\frac{5}{10},\qquad (-\infty,2)\ne(-\infty,2]
~~~

## Inspect the CLI result

~~~sh
python -m verimath "1/2" "0.5"
~~~

~~~json
{"status":"equivalent","message":"identical polynomial coefficients","side":null,"offset":null,"witness":null}
~~~

## Handle review explicitly

Read the structured result before assigning a reward. Retain its status, side, source byte offset and witness when present. An application can route review cases to a person or a separately measured policy. [API contracts](api.md) · [CLI exit codes](cli.md) · [Prepared references and limits](python.md)
