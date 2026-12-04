"""Check new scalar decisions independently, keeping held-out submissions private."""
import argparse
from collections import Counter
from functools import lru_cache
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import subprocess

from lark import Lark, Transformer, v_args
from lark.exceptions import LarkError
import sympy as sp
from sympy.polys.polyerrors import NotAlgebraic

from openr1_compare import DECISIONS, HERE, digest, grade, verified_partition
from openr1_full import question_id
from radicals import algebraically_equal, final_box
from verimath import _native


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


def development(path):
    counts = Counter()
    seen = set()
    for line in path.read_bytes().splitlines():
        row = json.loads(line)
        locator = (row["shard"], row["row"], row["generation"])
        if locator in seen or row["before"] in DECISIONS or row["after"] not in DECISIONS:
            raise ValueError(f"unexpected development transition at {locator}")
        seen.add(locator)
        counts[classify(row["key"], row["actual"], row["after"])] += 1
    return counts


def heldout(directory, baseline_python, transitions):
    baseline = json.loads((HERE / "openr1-v011-replay.json").read_bytes())
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    paths, known = verified_partition(directory, manifest, baseline)
    path = paths[18]
    data = subprocess.check_output([baseline_python, HERE / "openr1_compare.py", "--worker", path])
    header, *lines = data.splitlines()
    assert json.loads(header) == transitions["baseline"]
    seen, previous, outcomes = set(), Counter(), Counter()
    for (row, current), line in zip(grade(path), lines, strict=True):
        prompt = question_id(row["problem"])
        if prompt in known:
            continue
        seen.add(prompt)
        for before, result, response in zip(json.loads(line), current, row["generations"], strict=True):
            previous[before] += 1
            if before in DECISIONS and before != result.status:
                raise ValueError("previous held-out decision changed")
            if before not in DECISIONS and result.status in DECISIONS:
                outcomes[classify(row["answer"], response, result.status)] += 1
    assert sha256(b"".join(sorted(seen))).hexdigest() == baseline["holdout_sha256"]
    assert previous == transitions["previous_statuses"]["holdout"]
    return outcomes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("development_review", type=Path)
    parser.add_argument("--transitions", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--directory", type=Path, help="also evaluate the frozen held-out split")
    parser.add_argument("--baseline-python", type=Path)
    args = parser.parse_args()
    if bool(args.directory) != bool(args.baseline_python):
        parser.error("--directory and --baseline-python must be supplied together")
    transitions = json.loads(args.transitions.read_bytes())
    assert transitions["candidate_native_sha256"] == digest(_native.__file__)
    outcomes = {"development": development(args.development_review)}
    if args.directory:
        outcomes["holdout"] = heldout(args.directory, args.baseline_python, transitions)
    for part, counts in outcomes.items():
        gains = 0
        for change, n in transitions["changed_statuses"][part].items():
            before, after = change.split(" -> ")
            assert before not in DECISIONS
            if after in DECISIONS:
                gains += n
        assert counts.total() == gains
    sources = {name: sha256((HERE / name).read_text(encoding="utf-8").encode()).hexdigest()
               for name in ("radical_milestone_review.py", "radicals.py")}
    report = dict(outcomes=outcomes, oracle_sha256=sources, versions={p: version(p) for p in ("lark", "sympy")},
                  candidate_native_sha256=transitions["candidate_native_sha256"], revision=transitions["revision"])
    args.output.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(outcomes)
    if any(counts["disagreement"] for counts in outcomes.values()):
        raise SystemExit("independent mathematical disagreement")


if __name__ == "__main__":
    main()
