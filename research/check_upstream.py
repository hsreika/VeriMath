"""Ordinary arithmetic/formatting checks. Run in an isolated Math-Verify environment."""
import json
import logging
import platform
from importlib.metadata import version

from math_verify import parse, verify


def grade(left, right):
    def read(s):
        return parse(s, parsing_timeout=None, raise_on_error=True)

    return bool(verify(read(left), read(right), timeout_seconds=None, raise_on_error=True))


def observe(fn, *args):
    try:
        return fn(*args)
    except Exception as error:
        return {"error": type(error).__name__, "message": str(error)[:180]}


if __name__ == "__main__":
    logging.disable(logging.CRITICAL)
    examples = [
        (102, r"$\frac \pi4$", r"$\frac{\pi}{4}$", True),
        (100, r"$x \neq 1$", r"$1 \neq x$", True),
        (98, "$-1<x<1$", "$|x|<1$", True),
        (96, "$1<x<3$", "$3>x>1$", True),
        (93, "$1<x<3$", "$1<x<3<5$", True),
        (87, "$3=4$", "$1=1$", False),
        (85, r"$\frac{1}{3}$", r"The answer is $\frac{1}{3}.$", True),
    ]
    print(json.dumps({
        "platform": platform.platform(),
        "packages": {p: version(p) for p in ("math-verify", "sympy", "latex2sympy2-extended")},
        "checks": [{"issue": issue, "reference": a, "candidate": b, "mathematical": truth,
                    "observed": observe(grade, a, b)} for issue, a, b, truth in examples],
        "79_default": observe(lambda: [str(x) for x in parse(r"$4$", raise_on_error=True)]),
    }, indent=2))
