"""Audit end-of-sentence punctuation inside closed TeX spans on complete development responses."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

import sympy as sp
from sympy.parsing.latex import parse_latex

from algebra_milestone_review import solution_set
from choice_conclusions import graded_rows, partitions
from development_delta import compare_development
from functions_milestone_review import compare
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from radicals import final_box
from verimath import Verifier, _native


def read_answer(response):
    # Removing one stop leaves the source math, reasoning and closing delimiter intact.
    trimmed = response.rstrip()
    close = next((d for d in (r"\]", r"\)", "$$", "$") if trimmed.endswith(d)), None)
    content = trimmed[:-len(close)].rstrip() if close else ""
    if not content.endswith(".") or not content[:-1].rstrip().endswith("}"):
        raise ValueError("expected a single period immediately before the math span closes")
    i = len(content) - 1
    canonical = response[:i] + response[i+1:]
    answer = final_box(canonical)
    if answer is None:
        raise ValueError("expected a complete terminal box")
    return answer, canonical


def polynomial(text):
    # A formal identity in z implies the same identity upon substituting pi.
    if "z" in text or len(text) > 240 or text.count("^") > 10:
        raise ValueError("polynomial exceeds audit bounds")
    text = text.replace(r"\pi", "z").replace(r"\dfrac", r"\frac")
    if not re.fullmatch(r"(?:[xz0-9\s+*/^(){}-]|\\(?:frac|left|right))+", text):
        raise ValueError("expected a polynomial in the original symbols")
    if re.search(r"\d{6}", text) or not all(
            re.match(r"(?:[0-9](?!\d)|\{(?:[0-9]|1[0-6])\})", tail)
            for tail in text.split("^")[1:]):
        raise ValueError("polynomial coefficient or exponent exceeds audit bounds")
    text = re.sub(r"\\(?:left|right)(?=[()])", "", text)
    # Make the product of adjacent parenthesized powers explicit for Lark.
    text = re.sub(r"(\)\s*\^\s*(?:[0-9]|\{[0-9]+\}))\s*(?=\()", r"\1\\cdot ", text)
    expr = parse_latex(text, backend="lark")
    if not isinstance(expr, sp.Expr):
        raise ValueError("ambiguous polynomial syntax")
    return sp.Poly(expr, sp.Symbol("x"), sp.Symbol("z"), domain=sp.QQ)


def audit(entry):
    key = entry["expected"]
    answer, canonical = read_answer(entry["actual"])
    expected = entry["after"]
    if any(c in key for c in (",", ";", r"\cup")):
        empty = solution_set(key).symmetric_difference(solution_set(answer)).is_empty
        if empty is None:
            raise ValueError("undecided solution-set equality")
        verdict = "equivalent" if empty else "not_equivalent"
    else:
        verdict = compare(key, answer)
        if verdict not in ("equivalent", "not_equivalent") and polynomial(key) == polynomial(answer):
            verdict = "equivalent"
    if verdict != expected:
        raise ValueError("independent mathematical verdict differs")
    grade = Verifier(completion=True)
    if grade.verify(key, canonical).status != expected:
        raise ValueError("moving punctuation changed the submitted mathematics")
    visible = entry["actual"].rsplit("</think>", 1)[-1]
    if grade.verify(key, "Final answer: 999.\n" + visible).equivalent is not None:
        raise ValueError("conflicting earlier declaration received a decision")


def screen(directory, output):
    revision, paths, development = partitions(directory)
    counts, mismatches, fingerprint = Counter(), [], sha256()
    for shard, row, generation, text, _, grade, observed in graded_rows(paths, development):
        try:
            _, canonical = read_answer(text)
        except ValueError:
            continue
        possible = grade.verify(row["answer"], canonical).status
        if possible not in DECISIONS:
            continue
        q = question_id(row["problem"]).hex()
        counts[f"{observed} / punctuation moved: {possible}"] += 1
        fingerprint.update(f"{shard}:{q}:{generation}:{observed}:{possible}\n".encode())
        if possible == "not_equivalent":
            mismatches.append(dict(shard=shard, question=q, generation=generation))
    output.write_text(json.dumps(dict(dataset_revision=revision, partition="development",
        native_sha256=digest(_native.__file__), counts=counts, selected_sha256=fingerprint.hexdigest(),
        mismatch_locators=mismatches), indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--previous-python", type=Path)
    parser.add_argument("--review", type=Path)
    parser.add_argument("--screen", action="store_true")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.screen:
        screen(args.directory, args.output)
    elif args.previous_python and args.review:
        compare_development(args.directory, args.previous_python, args.review, args.output, audit)
    else:
        parser.error("provide --screen or both --previous-python and --review")
