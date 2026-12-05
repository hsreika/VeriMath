"""Check new scalar decisions independently, keeping held-out submissions private."""
from functools import lru_cache

from lark import Lark, Transformer, v_args
from lark.exceptions import LarkError
import sympy as sp
from sympy.polys.polyerrors import NotAlgebraic

from milestone_review import review
from radicals import algebraically_equal, final_box


def real_power(base, exponent):
    if not isinstance(exponent, sp.Rational) or abs(exponent.p) > 32 or exponent.q > 4:
        raise ValueError("power outside the review grammar")
    if base.is_zero and exponent <= 0 or exponent.q % 2 == 0 and base.is_nonnegative is not True:
        raise ValueError("undefined real power")
    return sp.real_root(base, exponent.q) ** exponent.p


@v_args(inline=True)
class Arithmetic(Transformer):
    integer = staticmethod(lambda n: sp.Integer(str(n)))
    add = staticmethod(lambda a, b: a + b)
    sub = staticmethod(lambda a, b: a - b)
    mul = staticmethod(lambda a, b: a * b)
    neg = staticmethod(lambda a: -a)
    pi = staticmethod(lambda: sp.pi)
    power = staticmethod(real_power)
    sqrt = staticmethod(lambda a: real_power(a, sp.Rational(1, 2)))

    def root(self, index, value):
        if index not in (2, 3, 4):
            raise ValueError("unsupported root index")
        return real_power(value, 1 / index)

    def div(self, numerator, denominator):
        if denominator.is_zero is not False:
            raise ValueError("uncertified denominator")
        return numerator / denominator


# A slash is accepted only in a braced integer ratio used as an exponent.
# Implicit multiplication requires a group, a radical, a fraction or pi on the right.
PARSER = Lark(r"""
    ?start: sum
    ?sum: product | sum "+" product -> add | sum "-" product -> sub
    ?product: unary | product ("*" | "\\cdot" | "\\times") unary -> mul
            | product symbolic_factor -> mul
    ?unary: factor | "-" unary -> neg | "+" unary
    ?factor: integer | integer "^" exponent -> power | symbolic_factor
    ?symbolic_factor: symbol | symbol "^" exponent -> power
    ?symbol: "(" sum ")" | "\\pi" -> pi
           | ("\\frac" | "\\dfrac" | "\\tfrac") group group -> div
           | "\\sqrt" group -> sqrt | "\\sqrt" "[" integer "]" group -> root
    ?exponent: DIGIT -> integer | group | "{" signed_integer "/" integer "}" -> div
    ?signed_integer: integer | "-" integer -> neg
    ?group: "{" sum "}"
    integer: INT
    DIGIT: /[0-9]/
    INT: /[0-9]{1,6}/
    %import common.WS
    %ignore WS
""", parser="lalr", transformer=Arithmetic())


@lru_cache(maxsize=1024)
def exact(text):
    if len(text) > 120 or text.count("^") > 3 or text.count("\\sqrt") > 5:
        raise ValueError("expression exceeds review bounds")
    value = PARSER.parse(text)
    if value.is_real is not True or value.is_finite is not True:
        raise ValueError("uncertified real scalar")
    return value


@lru_cache(maxsize=1024)
def independent_verdict(key, value):
    try:
        difference = sp.expand(exact(key) - exact(value))
        return "equivalent" if algebraically_equal(difference, sp.S.Zero) else "not_equivalent"
    except (LarkError, ValueError, NotAlgebraic):
        return None


def classify(key, completion, candidate):
    box = final_box(completion)
    if box is None:
        return "extraction abstention"
    verdict = independent_verdict(key.strip(), box)
    if verdict is None:
        return "arithmetic abstention"
    return verdict if candidate == verdict else "disagreement"


if __name__ == "__main__":
    review(classify, __doc__, ["radical_milestone_review.py"], "openr1-v011-replay.json")
