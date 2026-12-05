"""Certify new single-parameter polynomial identities on the original development protocol."""
from functools import lru_cache
from hashlib import sha256
import json
import platform
import random
import re

import sympy as sp
from verimath import Verifier

from algebra_milestone_review import arithmetic, X
from development_delta import interleaved_scalar_timings, run_comparison, time_comparisons
from radicals import final_box
from variable_gap_screen import WORDS
from trig import worker


@lru_cache(maxsize=1024)
def polynomial(text):
    names = {word for word in WORDS.findall(text) if not word.startswith("\\")}
    if len(names) != 1:
        raise ValueError("expected one named indeterminate")
    name, = names
    if len(name) != 1 or not name.isascii() or not name.islower():
        raise ValueError("expected one lowercase letter")
    expr = re.sub(r"\\(?:left|right)(?=[()])", "", text)
    expr = WORDS.sub(lambda m: "x" if m[0] == name else m[0], expr)
    value = arithmetic(expr.replace("×", "*").replace("−", "-"))
    return name, sp.Poly(value, X, domain="QQ")


def check_factor_form(text, key):
    name, reference = polynomial(key)
    text = re.sub(r"\s+|\\left|\\right", "", text)
    text = text.replace(r"\cdot", "*").replace(r"\times", "*")
    scalar = re.match(r"^[+-]?(?:\d+)?", text)[0]
    content = int(scalar) if scalar not in ("", "+", "-") else (-1 if scalar == "-" else 1)
    rest = text[len(scalar):]
    product = sp.Poly(content, X, domain="QQ")
    pattern = re.compile(r"\*?(\([^()]+\)|" + re.escape(name) + r")(?:\^(?:\{(\d+)\}|(\d+)))?")
    while rest:
        factor = pattern.match(rest)
        if not factor:
            raise ValueError("submission is not written as a product")
        _, part = polynomial(factor[1])
        multiplicity = int(factor[2] or factor[3] or "1")
        if (part.degree() != 1 or any(c.q != 1 for c in part.all_coeffs())
                or part.content() != 1 or multiplicity < 1):
            raise ValueError("expected primitive integer linear factors")
        product *= part ** multiplicity
        rest = rest[factor.end():]
    if product != reference:
        raise ValueError("independent factor product differs")


SOURCE = re.compile(r"(Factorize(?: the expression)?|Calculate):\s*\$([^=$]+)"
                    r"\s*=\s*(?:\\_|\.)*\$\s*\.?", re.I)
HEADING = re.compile(r"the (factorization|factorisation|factori[sz]ed form|value|result) of\s+"
                     r"(?:\\\(([^\n]+?)\\\)|\$([^$\n]+)\$)\s+is\s*:?\s*$", re.I)


def audit(entry):
    key, response = entry["expected"], entry["actual"]
    box = final_box(response)
    if box is None:
        raise ValueError("expected one terminal box")
    name, left = polynomial(key)
    other, right = polynomial(box)
    if entry["after"] != "equivalent" or name != other or left.degree() < 2 or left != right:
        raise ValueError("named rational polynomials disagree")

    # Read the operation and operand directly from the source question.
    source = SOURCE.fullmatch(entry["problem"].strip())
    if not source or polynomial(source[2].strip()) != (name, left):
        raise ValueError("the source question requires independent review")
    if source[1].lower().startswith("factor"):
        check_factor_form(box, key)

    head, marker, visible = response.partition("</think>")
    if not marker:
        head, visible = "", response
    prior = visible.rpartition(r"\boxed{")[0].rstrip()
    for delimiter in (r"\(", r"\[", "$$", "$"):
        if prior.endswith(delimiter):
            prior = prior[:-len(delimiter)].rstrip()
            break
    heading = HEADING.search(prior.splitlines()[-1])
    if not heading:
        raise ValueError("inspect the new polynomial result heading")
    subject = (heading[2] or heading[3]).strip()
    if polynomial(subject) != (name, left):
        raise ValueError("the response names a different operand")

    grader = Verifier(completion=True)
    def assert_review(expected, text):
        if grader.verify(expected, text).equivalent is not None:
            raise ValueError("uncertain control received a decision")

    assert_review(f"({key})+1", response)
    new_name = "p" if name == "n" else "n"
    assert_review(WORDS.sub(lambda m: new_name if m[0] == name else m[0], key), response)
    start = response.rindex(subject, 0, response.rindex(r"\boxed{"))
    assert_review(key, response[:start] + subject + "+1" + response[start+len(subject):])
    for extra in ("Final answer: 0.", f"We set {name}=3.", "Only for odd inputs.",
                  rf"We computed \(\frac{{{name}^2-1}}{{{name}-1}}\)."):
        assert_review(key, head + marker + "\n" + extra + "\n" + visible)


def timings(previous):
    cases = [(f"({name}+{i})^2", f"{name}^2+{2*i}{name}+{i*i}", True)
             for name in "anpk" for i in range(1, 9)]
    controls = [(f"(x+{i})^2", f"x^2+{2*i}x+{i*i + int(not same)}", same)
                for i in range(1, 17) for same in (False, True)]
    forms = []
    for i in range(1, 17):
        key = f"x^2-{i*i}"
        forms.extend([(key, f"(x-{i})(x+{i})", True),
                      (key, f"(x-{i})(x+{i+1})", False), (key, key, None)])
    for group in (cases, controls, forms):
        random.Random(1729).shuffle(group)
    focused, ordinary = time_comparisons(previous, cases, controls)
    verifier = Verifier(answer_type="linear_factorization", workers=1, cache_size=0)
    grade = lambda a, b: verifier.verify(a, b).equivalent
    if any(grade(a, b) is not truth for a, b, truth in forms):
        raise ValueError("factorization contract changed")
    form_run = worker("verimath", forms, 5, grade)
    return dict(platform=platform.platform(), python=platform.python_version(), rows=len(cases),
                corpus_sha256=sha256(json.dumps(cases).encode()).hexdigest(), focused=focused,
                factorization=dict(rows=len(forms), expected_abstentions=16, measurement=form_run),
                scalar_control=ordinary, **interleaved_scalar_timings(previous, controls))


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
