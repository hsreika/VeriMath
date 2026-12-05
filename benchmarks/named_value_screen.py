"""Measure named scalar conclusions and independent single-parameter arithmetic witnesses on development."""
import argparse
from collections import Counter
from fractions import Fraction
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re

from choice_conclusions import graded_rows, partitions
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from radicals import exact_latex, final_box
from verimath import _native

NAME = r"([a-z]|\\(?:alpha|beta|gamma|delta|theta|lambda|mu))"
ASSIGNMENT = re.compile(r"\s*" + NAME + r"\s*=\s*(.{1,100})\s*")
HEADING = re.compile(r"(?:^|[.!]\s+|\n)\s*(?:(?:therefore|thus|hence|so),\s*)?"
                     r"(?:the (?:(?:unique|only) )?(?:value|solution)(?: of| for)?|we obtain|we get)"
                     r"\s*\\\(\s*" + NAME + r"\s*\\\)\s+is\s*:?\s*(?:\\\[|\\\(|\$+)?\s*$", re.I)
MATH = re.compile(r"\\\((.*?)\\\)|\\\[(.*?)\\\]|\$\$(.*?)\$\$|(?<!\$)\$([^$\n]+)\$(?!\$)", re.S)


@lru_cache(maxsize=4096)
def scalar(source):
    commands = r"\\(?:tfrac|dfrac|frac|sqrt|pi|cdot|times|left|right)\b"
    if not re.fullmatch(r"[-+0-9\\A-Za-z{}^/.*()\s]+", source) or re.search("[a-zA-Z]", re.sub(commands, "", source)):
        return None
    return exact_latex(source, allow_pi=True)


def affine(text, name):
    # An integer linear form, with juxtaposition allowed only for a numeric
    # coefficient next to the chosen variable. Layout may not join two digits.
    term = re.compile(r"([+-]?)\s*(?:(\d+)\s*(?:(?:\*\s*)?(" + re.escape(name) +
                      r")(?![A-Za-z]))?|(" + re.escape(name) + r")(?![A-Za-z]))")
    a = b = 0
    tail = text.strip()
    for i in range(12):
        match = term.match(tail)
        if match is None or (i and not match[1]):
            return None
        coeff = int(match[2] or 1) * (-1 if match[1] == "-" else 1)
        if match[3] or match[4]:
            a += coeff
        else:
            b += coeff
        tail = tail[match.end():].strip()
        if not tail:
            return a, b
    return None


def affine_witnesses(prefix, name):
    roots = set()
    for span in MATH.finditer(prefix):
        math = next(x for x in span.groups() if x is not None)
        if len(math) > 512:
            continue
        for step in re.split(r"\\(?:implies|Rightarrow|Longrightarrow)(?![A-Za-z])|⇒", math):
            sides = step.strip().split("=")
            if len(sides) != 2 or any(s.strip() == name for s in sides):
                continue
            forms = [affine(s, name) for s in sides]
            if None in forms:
                continue
            (a, b), (c, d) = forms
            if a != c:
                roots.add(Fraction(d-b, a-c))
    return roots


def run(directory, review_path):
    revision, paths, development = partitions(directory)
    count, keys, transitions, witnesses = 0, 0, Counter(), Counter()
    locators, prompts = sha256(), set()
    witness_context = Counter()
    with review_path.open("w", encoding="utf-8") as review:
        for shard, row, gen, text, alphabet, _, status in graded_rows(paths, development):
            count += 1
            if status in DECISIONS or alphabet:
                continue
            key = ASSIGNMENT.fullmatch(row["answer"])
            if key is None or (expected := scalar(key[2].strip())) is None:
                continue
            keys += 1
            box = final_box(text)
            if not box:
                continue
            visible = text.rsplit("</think>", 1)[-1]
            prefix = visible[:visible.rfind(r"\boxed{")]
            explicit, heading = ASSIGNMENT.fullmatch(box), HEADING.search(prefix)
            if explicit and explicit[1] == key[1]:
                kind, submitted = "boxed assignment", scalar(explicit[2].strip())
            elif heading and heading[1] == key[1]:
                kind, submitted = "named value heading", scalar(box.strip())
            else:
                continue
            if submitted is None:
                continue
            matches = bool(submitted == expected)
            transitions[f"{kind} / {'match' if matches else 'mismatch'}"] += 1
            roots = affine_witnesses(prefix, key[1])
            category = ("none" if not roots else "consistent with box" if len(roots) == 1 and next(iter(roots)) == submitted
                        else "disagrees or conflicts")
            witnesses[category] += 1
            if category == "consistent with box":
                if re.search(r"\bparallel\b|\bperpendicular\b|\\parallel\b|\\perp\b", row["problem"], re.I):
                    witness_context["parallel or perpendicular marker"] += 1
                if re.search(r"\(1\).*?\(2\)|（1）.*?（2）|\(i\).*?\(ii\)", row["problem"], re.S | re.I):
                    witness_context["explicit multipart marker"] += 1
            q = question_id(row["problem"]).hex()
            prompts.add(q)
            locator = [shard, q, gen, kind, matches, sorted(str(value) for value in roots)]
            locators.update(json.dumps(locator).encode() + b"\n")
            record = dict(locator=locator, key=row["answer"], box=box, problem=row["problem"], actual=text)
            review.write(json.dumps(record) + "\n")
    if count != 440433:
        raise ValueError("unexpected development population")
    return dict(partition="development", revision=revision, generations=count, native_sha256=digest(_native.__file__),
                eligible_abstentions=keys, named_records=transitions.total(), distinct_prompts=len(prompts),
                isolated_value_comparisons=transitions, affine_witnesses=witnesses, aligned_witness_context=witness_context, locators_sha256=locators.hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--review", type=Path, required=True)
    args = parser.parse_args()
    result = run(args.directory, args.review)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
