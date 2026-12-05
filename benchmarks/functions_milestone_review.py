"""Independently compare final boxes with their keys on the frozen functions milestone."""
import argparse
from collections import Counter
from functools import lru_cache
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import re

from lark import Lark, v_args
from lark.exceptions import LarkError
from mpmath import iv
import sympy as sp

from algebra_milestone_review import Arithmetic
from milestone_review import heldout
from openr1_compare import DECISIONS, HERE, digest
from radicals import final_box
from verimath import _native


@v_args(inline=True)
class Constants(Arithmetic):
    pi = staticmethod(lambda: sp.pi)

    def power(self, base, exponent):
        if not base.is_Rational or not exponent.is_Integer or not 0 <= exponent <= 16:
            raise ValueError("outside the review grammar")
        if base == 0 and exponent == 0:
            raise ValueError("indeterminate power")
        return base ** exponent

    def ln(self, x):
        if x.is_positive is not True:
            raise ValueError("log argument outside positive reals")
        return sp.log(x)

    def log_base(self, base, x):
        return self.div(self.ln(x), self.ln(base))

    def asin(self, x):
        if (1 - abs(x)).is_nonnegative is not True:
            raise ValueError("arcsine argument outside the unit interval")
        return sp.asin(x)

    def acos(self, x):
        if (1 - abs(x)).is_nonnegative is not True:
            raise ValueError("arccosine argument outside the unit interval")
        return sp.acos(x)

    def atan(self, x):
        return sp.atan(x)


PARSER = Lark(r"""
    ?start: sum
    ?sum: term | sum "+" term -> add | sum "-" term -> sub
    ?term: signed | term ("*" | "\\cdot" | "\\times") signed -> mul
         | term "/" signed -> div | term symbolic -> mul
    ?signed: power | "+" signed | "-" signed -> neg
    ?power: number | number "^" exponent -> power | symbolic
    ?symbolic: atom | atom "^" exponent -> power
    ?exponent: DIGIT -> number | group
    ?atom: "(" sum ")" | "\\frac" group group -> div | "\\sqrt" group -> sqrt
         | "\\ln" arg -> ln | "\\log" "_" base arg -> log_base
         | "\\arcsin" arg -> asin | "\\arccos" arg -> acos | "\\arctan" arg -> atan
         | "\\pi" -> pi
    ?arg: number | group | atom
    ?base: DIGIT -> number | group
    ?group: "{" sum "}"
    number: NUMBER
    DIGIT: /[0-9]/
    NUMBER: /(?:[0-9]{1,8}(?:\.[0-9]{1,12})?|\.[0-9]{1,12})/
    %import common.WS
    %ignore WS
""", parser="lalr", transformer=Constants())


@lru_cache(maxsize=2048)
def scalar(text):
    if len(text) > 200 or text.count("^") > 3:
        raise ValueError("expression exceeds review bounds")
    text = re.sub(r"\\(?:left|right)\s*(?=[()])", "", text.strip())
    expr = PARSER.parse(text.replace(r"\dfrac", r"\frac").replace(r"\tfrac", r"\frac"))
    if expr.is_finite is not True or expr.is_real is not True:
        raise ValueError("expected a finite real scalar")
    return prime_logs(expr)


def prime_logs(expr):
    expr = sp.expand_log(expr)
    logs = {}
    for term in expr.atoms(sp.log):
        arg = term.args[0]
        if arg.is_Integer and arg > 1 and int(arg).bit_length() <= 32:
            logs[term] = sum(power * sp.log(prime) for prime, power in sp.factorint(arg).items())
    return expr.xreplace(logs)


def enclosure(expr):
    """Outward-rounded real intervals used only for separation or a winding-number bound."""
    if expr.is_Rational:
        return iv.mpf(int(expr.p)) / int(expr.q)
    if expr == sp.pi:
        return iv.pi
    args = [enclosure(arg) for arg in expr.args]
    if expr.is_Add:
        return sum(args)
    if expr.is_Mul:
        result = iv.mpf(1)
        for value in args:
            result *= value
        return result
    if expr.is_Pow:
        return args[0] ** args[1]
    if expr.func == sp.log:
        return iv.ln(args[0])
    if expr.func == sp.atan:
        return iv.atan2(args[0], 1)
    if expr.func in (sp.asin, sp.acos):
        x = args[0]
        y = iv.sqrt(1 - x*x)
        return iv.atan2(x, y) if expr.func == sp.asin else iv.atan2(y, x)
    raise ValueError("no interval rule")


@lru_cache(maxsize=2048)
def compare(key, actual):
    try:
        return compare_values(scalar(key), scalar(actual))
    except (LarkError, ValueError, ZeroDivisionError, NotImplementedError):
        return "symbolic abstention"


def compare_values(left, right):
    difference = sp.cancel(left - right)
    if difference == 0:
        return "equivalent"
    region = enclosure(difference)
    if region > 0 or region < 0:
        return "not_equivalent"
    if left.has(sp.asin, sp.acos, sp.atan) or right.has(sp.asin, sp.acos, sp.atan):
        if region > -2*iv.pi and region < 2*iv.pi:
            if all(sp.simplify(f(left) - f(right)) == 0 for f in (sp.sin, sp.cos)):
                return "equivalent"
    return "symbolic abstention"


def classify(key, text, candidate):
    box = final_box(text)
    if box is None:
        return "extraction abstention"
    independent = compare(key, box)
    if independent in DECISIONS and independent != candidate:
        return "disagreement"
    return independent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("development_review", type=Path)
    parser.add_argument("--transitions", type=Path, required=True)
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    transitions = json.loads(args.transitions.read_bytes())
    assert transitions["candidate_native_sha256"] == digest(_native.__file__)
    iv.dps = 35
    seen, observed, counts, losses = set(), Counter(), Counter(), []
    for line in args.development_review.read_bytes().splitlines():
        row = json.loads(line)
        locator = (row["shard"], row["row"], row["generation"])
        assert locator not in seen
        seen.add(locator)
        before, after = row["before"], row["after"]
        observed[f"{before} -> {after}"] += 1
        if after in DECISIONS and before not in DECISIONS:
            counts[classify(row["key"], row["actual"], after)] += 1
        elif before in DECISIONS and after not in DECISIONS:
            losses.append(dict(locator=locator, before=before, after=after))
        else:
            raise ValueError(f"unexpected verdict transition at {locator}")
    dev = transitions["changed_statuses"]["development"]
    assert observed == {k: n for k, n in dev.items() if DECISIONS.intersection(k.split(" -> "))}
    frozen = heldout(args.directory, args.baseline_python, transitions, classify, HERE/"algebra-milestone-replay.json")
    assert frozen.total() == sum(n for k, n in transitions["changed_statuses"]["holdout"].items()
                                 if k.split(" -> ")[1] in DECISIONS)
    outcomes = dict(development=counts, holdout=frozen)
    inputs = ("functions_milestone_review.py", "algebra_milestone_review.py", "milestone_review.py",
              "radicals.py", "openr1_compare.py", "openr1_full.py")
    report = dict(outcomes=outcomes, lost_development_decisions=losses, revision=transitions["revision"],
                  native_sha256=transitions["candidate_native_sha256"], interval_decimal_digits=iv.dps,
                  versions={n: version(n) for n in ("sympy", "mpmath", "lark")},
                  oracle_sha256={n: sha256((HERE/n).read_text(encoding="utf-8").encode()).hexdigest() for n in inputs})
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True)+"\n", encoding="utf-8")
    print(outcomes)
    if any(c["disagreement"] for c in outcomes.values()):
        raise SystemExit("independent reviewer found a disagreement")


if __name__ == "__main__":
    main()
