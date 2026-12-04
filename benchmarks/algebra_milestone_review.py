"""Check newly graded equations and intervals by independently computing their real solution sets."""
from functools import lru_cache
import operator
import re

from lark import Lark, Transformer, v_args
from lark.exceptions import LarkError
import sympy as sp

from milestone_review import review
from quadratic_boundaries import parse_intervals
from radicals import final_box

X = sp.Symbol("x", real=True)
OPERATORS = {"=": sp.Eq, "!=": sp.Ne, "<": sp.Lt, "<=": sp.Le, ">": sp.Gt, ">=": sp.Ge}
RELATION = re.compile(r"(<=|>=|!=|=|<|>)")
TEX_RELATIONS = {r"\leqslant": "<=", r"\leq": "<=", r"\le": "<=", r"\geqslant": ">=",
                 r"\geq": ">=", r"\ge": ">=", r"\ne": "!=", r"\neq": "!="}


@v_args(inline=True)
class Arithmetic(Transformer):
    number = staticmethod(lambda n: sp.Rational(str(n)))
    variable = staticmethod(lambda: X)
    add = staticmethod(operator.add)
    sub = staticmethod(operator.sub)
    mul = staticmethod(operator.mul)
    neg = staticmethod(operator.neg)

    def div(self, a, b):
        if b.free_symbols or b.is_zero is not False:
            raise ValueError("division requires a certified nonzero constant")
        return a / b

    def sqrt(self, a):
        if a.free_symbols or a.is_nonnegative is not True:
            raise ValueError("square root requires a nonnegative constant")
        return sp.sqrt(a)

    def power(self, base, exponent):
        if not isinstance(exponent, sp.Rational) or abs(exponent.p) > 8 or exponent.q > 4:
            raise ValueError("exponent exceeds review bounds")
        if exponent < 0 or exponent.q != 1:
            if base.free_symbols or base.is_positive is not True:
                raise ValueError("fractional and negative powers require a positive constant")
        return base ** exponent


PARSER = Lark(r"""
    ?start: sum
    ?sum: product | sum "+" product -> add | sum "-" product -> sub
    ?product: signed | product ("*" | "\\cdot" | "\\times") signed -> mul
            | product "/" signed -> div | product symbolic_power -> mul
    ?signed: power | "-" signed -> neg | "+" signed
    ?power: number | number "^" exponent -> power | symbolic_power
    ?symbolic_power: atom | atom "^" exponent -> power
    ?atom: "x" -> variable | "(" sum ")"
         | ("\\frac" | "\\dfrac" | "\\tfrac") group group -> div | "\\sqrt" group -> sqrt
    ?exponent: DIGIT -> number | group
    ?group: "{" sum "}"
    number: NUMBER
    DIGIT: /[0-9]/
    NUMBER: /(?:[0-9]{1,12}(?:\.[0-9]{1,16})?|\.[0-9]{1,16})/
    %import common.WS
    %ignore WS
""", parser="lalr", transformer=Arithmetic())


@lru_cache(maxsize=2048)
def arithmetic(text):
    text = text.strip()
    if len(text) > 180 or text.count("^") > 4 or text.count(r"\sqrt") > 6:
        raise ValueError("expression exceeds review bounds")
    if text.startswith("|") and text.endswith("|") and text.count("|") == 2:
        return sp.Abs(arithmetic(text[1:-1]))
    return PARSER.parse(text)


def endpoint(text):
    value = text.strip()
    if value in (r"\infty", r"+\infty", r"-\infty"):
        return -sp.oo if value.startswith("-") else sp.oo
    point = arithmetic(value)
    if point.free_symbols or point.is_real is not True or point.is_finite is not True:
        raise ValueError("endpoint must be a finite real constant")
    return point


@lru_cache(maxsize=1024)
def solution_set(text):
    if len(text) > 420:
        raise ValueError("answer exceeds review bounds")
    text = re.sub(r"\\(?:left|right)(?=[()\[\]|])", "", text.strip())
    membership = re.match(r"x\s*(?:\\in(?![A-Za-z])|∈)\s*", text)
    if membership:
        text = text[membership.end():]
    if re.search(r"[,;]", text):
        return parse_intervals(text.replace(";", ","), endpoint)
    if membership:
        raise ValueError("expected an interval or interval union")
    text = re.sub(r"\\[A-Za-z]+", lambda m: TEX_RELATIONS.get(m[0], m[0]), text)
    text = text.translate(str.maketrans({"≤": "<=", "≥": ">=", "≠": "!="}))
    chain = RELATION.split(text)
    if not 3 <= len(chain) <= 9:
        raise ValueError("expected a short chain of real predicates")
    left = arithmetic(chain[0])
    result = sp.S.Reals
    for op, term in zip(chain[1::2], chain[2::2], strict=True):
        right = arithmetic(term)
        difference = left - right
        absolute_values = difference.atoms(sp.Abs)
        if any(sp.Poly(m.args[0], X).degree() > 1 for m in absolute_values):
            raise ValueError("unsupported absolute value")
        if sp.Poly(difference.xreplace({m: m.args[0] for m in absolute_values}), X).degree() > 2:
            raise ValueError("predicate exceeds quadratic review bounds")
        proposition = OPERATORS[op](left, right)
        if proposition is sp.true:
            link = sp.S.Reals
        elif proposition is sp.false:
            link = sp.S.EmptySet
        elif op in ("=", "!="):
            roots = sp.solveset(difference, X, domain=sp.S.Reals)
            link = roots if op == "=" else sp.S.Reals - roots
        else:
            link = sp.solve_univariate_inequality(proposition, X, relational=False)
        if link.has(sp.ConditionSet):
            raise ValueError("uncertified solution set")
        result = result.intersect(link)
        left = right
    return result


def classify(key, completion, candidate):
    actual = final_box(completion)
    if actual is None:
        return "extraction abstention"
    try:
        difference = solution_set(key).symmetric_difference(solution_set(actual))
        if difference.is_empty is None:
            return "solution-set abstention"
        independent = "equivalent" if difference.is_empty else "not_equivalent"
    except (LarkError, ValueError, NotImplementedError, sp.PolynomialError):
        return "solution-set abstention"
    return independent if independent == candidate else "disagreement"


if __name__ == "__main__":
    review(classify, __doc__, ["algebra_milestone_review.py", "quadratic_boundaries.py"],
           "radical-milestone-replay.json")
