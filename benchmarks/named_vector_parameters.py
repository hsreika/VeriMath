"""Independently solve a bounded family of source questions in the named-value screen."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import re

from named_value_screen import ASSIGNMENT, affine, scalar
from openr1_full import question_id


def unique_parameter(a, b, relation):
    """Require nonzero directions and a unique rational root of affine constraints."""
    def product(u, v):
        return u[0]*v[0], u[0]*v[1] + u[1]*v[0], u[1]*v[1]

    if relation == "parallel":
        equations = []
        for i, j in combinations(range(len(a)), 2):
            p, q = product(a[i], b[j]), product(a[j], b[i])
            equations.append(tuple(x-y for x, y in zip(p, q, strict=True)))
    else:
        terms = [product(x, y) for x, y in zip(a, b, strict=True)]
        equations = [tuple(map(sum, zip(*terms, strict=True)))]
    if any(square or (not linear and constant) for square, linear, constant in equations):
        return None
    roots = {Fraction(-constant, linear) for _, linear, constant in equations if linear}
    if len(roots) != 1:
        return None
    root, = roots
    if any(all(slope*root+offset == 0 for slope, offset in vector) for vector in (a, b)):
        return None
    return root


def solve(problem, field):
    text = problem.replace("−", "-").replace("λ", r"\lambda").replace("$", "")
    text = re.sub(r"\\(?:left|right)(?![A-Za-z])", "", text)
    text = re.sub(r"\\(?:vec|overrightarrow)\s*\{\s*([a-z])\s*\}", r"@\1", text)
    text = text.replace(r"\parallel", " parallel ").replace(r"\perp", " perpendicular ")
    vectors = {}

    def binding(match):
        coordinates = tuple(affine(x, field) for x in match[2].split(","))
        if match[1] in vectors or not 2 <= len(coordinates) <= 3 or None in coordinates:
            raise ValueError("expected two distinct named vectors of bounded affine coordinates")
        vectors[match[1]] = coordinates
        return "@" + match[1]

    # Consume the entire question in one of the supported direct forms. Extra
    # constraints and references to sums or differences of vectors require review.
    try:
        text = re.sub(r"@([a-z])\s*=\s*\(([^()]{1,80})\)", binding, text)
    except ValueError:
        return None
    if len(vectors) != 2:
        return None
    a, b = vectors.values()
    if len(a) != len(b):
        return None
    find = r"(?:find|determine) the value of (?:the real number )?" + re.escape(field)
    name = r"(?:the )?(?:vector )?@([a-z])"
    relation = name + r" (?:is )?(parallel|perpendicular)(?: to)? " + name
    text = re.sub(r"\s+", " ", text.strip()).lower().rstrip(".")
    text = re.sub(r"^(?:given|let) (?:that )?(?:(?:the |two )?vectors? )?", "", text, count=1)
    declaration = name + r"(?: and |, (?:and )?)" + name
    forms = (
        relation + r", " + find,
        declaration + r"[.,] " + find + r" (?:such that|if) " + relation,
        declaration + r"[.,] (?:and (?:it is known |knowing )?that |if |and |where )?" + relation + r", " + find,
    )
    for form in forms:
        match = re.fullmatch(form, text)
        if match:
            left, op, right = match.groups()[-3:]
            if {left, right} == set(vectors):
                return unique_parameter(a, b, op)
    return None


def run(path, screen):
    counts, prompts, fingerprint = Counter(), set(), sha256()
    rows = 0
    checked = sha256()
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            row = json.loads(line)
            locator = row["locator"]
            if question_id(row["problem"]).hex() != locator[1]:
                raise ValueError("source question differs from its recorded locator")
            rows += 1
            fingerprint.update(json.dumps(locator).encode() + b"\n")
            key = ASSIGNMENT.fullmatch(row["key"])
            value = solve(row["problem"], key[1])
            if value is None:
                continue
            explicit = ASSIGNMENT.fullmatch(row["box"])
            submitted = scalar((explicit[2] if explicit else row["box"]).strip())
            expected = scalar(key[2].strip())
            if not (value == expected and value == submitted):
                raise ValueError(f"source contradicts a stored or submitted value at {locator[:3]}")
            prompts.add(locator[1])
            counts["independently solved"] += 1
            if len(locator[-1]) == 1 and Fraction(locator[-1][0]) == value:
                counts["also has matching affine witness"] += 1
            checked.update(json.dumps([locator[:3], str(value)]).encode() + b"\n")
    if rows != screen["named_records"] or fingerprint.hexdigest() != screen["locators_sha256"]:
        raise ValueError("input differs from the development screen")
    return dict(screen_locators_sha256=fingerprint.hexdigest(), screened=rows, counts=counts,
                distinct_solved_prompts=len(prompts), checked_solutions_sha256=checked.hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review", required=True, type=Path)
    parser.add_argument("--screen", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    result = run(args.review, json.loads(args.screen.read_bytes()))
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
