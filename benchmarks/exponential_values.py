"""Audit exact exponential answers on the frozen development split."""
from functools import lru_cache
from hashlib import sha256
import json
import platform
import random
import re

import sympy as sp
from verimath import Verifier

from algebra_milestone_review import X, arithmetic
from development_delta import interleaved_scalar_timings, run_comparison, time_comparisons
from radicals import final_box


def polynomial(text):
    # Only a fully written power can exceed the shared review parser's cap of 8.
    power = re.fullmatch(r"e\^\{([1-9][0-9]?)\}", text.strip())
    if power:
        return X ** int(power[1])
    if re.search(r"(?<![A-Za-z])x(?![A-Za-z])", text):
        raise ValueError("unexpected second variable")
    marked = re.sub(r"\\[A-Za-z]+|[A-Za-z]+", lambda m: "x" if m[0] == "e" else m[0], text)
    return sp.Poly(arithmetic(marked), X, domain="QQ").as_expr()


@lru_cache(maxsize=128)
def source_answer(prompt):
    # Transcriptions of the original questions, keyed by normalized prompt digest.
    x = sp.Symbol("x", positive=True)
    exp, log = sp.exp, sp.log
    limits = {
        "ffb8cfa99c2f": ((x+1)/(x-1), 2*x, sp.oo),
        "71bf3aabf0bd": (1+sp.tan(x)**2, 2/sp.tan(x)**2, 0),
        "a9f7442cb094": ((2*x*x+2*x+3)/(2*x*x+2*x+1), 3*x*x-7, sp.oo),
        "f705df38a82a": ((2*x-1)/x, 1/(x**sp.Rational(1,5)-1), 1),
        "7758dccef84a": ((2-x)/x, 1/log(2-x), 1),
        "37d732e9e9ed": ((x+4)/(x+2), x, sp.oo),
        "4eb5ed173578": (2*exp(x-2)-1, (3*x+2)/(x-2), 2),
        "440e716e50a9": ((2*x-1)/x, 1/(x**sp.Rational(1,3)-1), 1),
        "31e2de067ae9": ((3*x-1)/(x+1), 1/(x**sp.Rational(1,3)-1), 1),
        "9493fd096c6c": (sp.tan(x), 1/sp.cos(3*sp.pi/4-x), sp.pi/4),
        "419f6d3ca8b3": ((x+1)/(x-1), x, sp.oo),
        "0e8ac70e16d8": ((2*x*x+21*x-7)/(2*x*x+18*x+9), 2*x+1, sp.oo),
        "3315608d20f0": (2*exp(x-1)-1, (3*x-1)/(x-1), 1),
        "b3297390bcd1": ((x**3+x+1)/(x**3+2), 2*x*x, sp.oo),
        "474cf4f130f2": ((x+5)/(x-7), x/6+1, sp.oo),
    }
    if prompt in limits:
        base, exponent, point = limits[prompt]
        directions = ("-",) if point == sp.oo else ("+", "-")
        values = []
        for direction in directions:
            if sp.limit(base, x, point, dir=direction) != 1:
                raise ValueError("base must tend to one")
            values.append(exp(sp.limit((base-1)*exponent, x, point, dir=direction)))
        if len(set(values)) != 1:
            raise ValueError("one-sided values disagree")
        return values[0]
    integrals = [
        ({"94b400a6e2a7"}, (x*x+log(x*x))/x, 1, sp.E),
        ({"71a2856816b2","2c27d4d88106"}, 2*x+1/x, 1, sp.E),
        ({"45dd47bbd128","bc36118fb2e6","265aa4c15ebf","9eac43558fe5"}, exp(x)+x, 0, 1),
        ({"87c65b8c4723"}, 3*x*x+exp(x)+1, 0, 1),
        ({"e33202318548"}, x*x+exp(x)-sp.Rational(1,3), 0, 1),
        ({"0dbbf32ee565","143b613a745e"}, x+exp(x), 0, 2),
    ]
    for prompts, integrand, lower, upper in integrals:
        if prompt in prompts:
            return sp.integrate(integrand, (x, lower, upper))
    if prompt == "2418f8050639":
        # u=sqrt((2-x)/(2+x)) maps x=0..2 to u=1..0.
        u = sp.sqrt((2-x)/(2+x))
        derivative = -2/((2+x)*sp.sqrt(4-x*x))
        if sp.factor((sp.diff(u,x)/derivative)**2) != 1 or sp.diff(u,x).subs(x,1) >= 0:
            raise ValueError("invalid change of variable")
        return sp.integrate(exp(x)/2, (x, u.subs(x,2), u.subs(x,0)))
    raise ValueError(f"new source requires independent review: {prompt}")


def audit(entry):
    text, key = entry["actual"], entry["expected"]
    box = final_box(text)
    if box is None or entry["after"] != "equivalent":
        raise ValueError("unreviewed submission form or verdict")
    left, right = polynomial(key), polynomial(box)
    if sp.expand(left-right) != 0:
        raise ValueError("key and box disagree")
    source = source_answer(entry["question_sha256"][:12])
    if sp.simplify(source-right.subs(X,sp.E)) != 0:
        raise ValueError("box disagrees with independently solved question")
    head, wrapped, visible = text.partition("</think>")
    if not wrapped:
        head, visible = "", text
    voter = Verifier(completion=True, workers=1)
    conflict = head + wrapped + "\nFinal answer: 0.\n" + visible
    if voter.verify(key, conflict).equivalent is not None or voter.verify(f"({key})+1", text).equivalent is True:
        raise ValueError("conflict or perturbed reference accepted")

    for extra in (r"We set \(e=3\).", r"We simplified \(\frac{e^2-1}{e-1}\).",
                  r"We computed a sequence. The limit is 7."):
        qualified = head + wrapped + "\n" + extra + "\n" + visible
        if voter.verify(key, qualified).equivalent is not None:
            raise ValueError("local binding, omitted pole or earlier conclusion accepted")


def timings(previous):
    cases = [(rf"\exp({i})", rf"\frac{{\exp({i+1})}}{{\exp(1)}}" + ("" if same else "+1"), same)
             for i in range(1,17) for same in (False,True)]
    controls = [(f"2*x+{i}", f"{i+(not same)}+x+x", same) for i in range(1,17) for same in (False,True)]
    for group in (cases, controls):
        random.Random(1729).shuffle(group)
    focused, ordinary = time_comparisons(previous, cases, controls)
    return dict(platform=platform.platform(), python=platform.python_version(), rows=len(cases),
                corpus_sha256=sha256(json.dumps(cases).encode()).hexdigest(), focused=focused,
                scalar_control=ordinary, **interleaved_scalar_timings(previous,controls))


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
