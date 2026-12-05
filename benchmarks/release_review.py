"""Audit newly decided pairs against independently implemented readers, preserving oracle abstentions."""
import argparse
from collections import Counter
from importlib.metadata import version
import json
from pathlib import Path
import re

from lark.exceptions import LarkError
import sympy as sp

import algebra_milestone_review as algebra
import binary_answers
import functions_milestone_review as functions
import marked_percentages
import measured_quantities
from cartesian_lines import coefficients
from display_period import read_answer
from exponential_values import polynomial as exponential
from matrices import matrix
from named_polynomials import polynomial
import radical_milestone_review as radicals
from listed_sets import read_set, same_members
from marked_angles import final_degrees
from milestone_review import heldout
from openr1_full import source
from coordinate_gap_screen import entries
from openr1_choices import terminal_label
from openr1_compare import DECISIONS, HERE, digest
from radicals import final_box
from verimath import _native


def classify(key, text, candidate, question):
    def checked(family, equal):
        return family if equal == (candidate == "equivalent") else "disagreement"

    key = key.strip()
    box = final_box(text)
    label = terminal_label(key, "ABCDE")
    if label and question["question_type"] == "MCQ":
        answer = terminal_label(text, "ABCDE")
        if answer:
            return checked("choice identifier", label == answer)
    angle = re.fullmatch(r"(\d+)\s*(?:°|\^\{\\circ\}|\^\\circ)", key)
    degrees = final_degrees(text) if angle else None
    if degrees is not None:
        return checked("degree measure", int(angle[1]) == degrees)
    try:
        if box and key.startswith((r"\{", r"\left\{")):
            return checked("finite set", same_members(read_set(key), read_set(box)))
        if "%" in key or "percent" in key:
            difference = marked_percentages.magnitude(key) - marked_percentages.final_percentage(text)
            if difference.is_zero is not None:
                return checked("percentage", difference.is_zero)
        if re.search(r"\b(yes|no|true|false)\b", key, re.I):
            a, b = binary_answers.literal(key), binary_answers.submitted(text)
            if b in (a, binary_answers.OPPOSITE[a]):
                return checked("binary word", a == b)
        if re.search(r"\\(?:text|mathrm)|[a-z]$", key):
            left = measured_quantities.measurement(key)
            right = measured_quantities.submitted(text)
            if left and right and left[0] == right[0]:
                equal = sp.simplify(left[1] - right[1]).is_zero
                if equal is not None:
                    return checked("physical measurement", equal)
    except (LarkError, ValueError, IndexError, NotImplementedError, sp.PolynomialError):
        pass
    # Cross-check families selected on development before the release freeze.
    # Convert angles to exact symbolic radians; never infer a missing unit.
    def angle_value(value):
        normalized = re.sub(r"\\(?:text|mathrm)\{\s*(degrees?|rad(?:ians?)?)\s*\}", r" \1", value.strip())
        m = re.fullmatch(r"(.+?)\s*(°|\^\{\\circ\}|\^\\circ|degrees?|rad(?:ians?)?)", normalized)
        if not m:
            raise ValueError("explicit angle unit required")
        number = m[1].strip().removesuffix(r"\,").strip()
        return functions.scalar(number.replace(r"\dfrac", r"\frac")) * (1 if m[2].startswith("rad") else sp.pi / 180)

    try:
        key_angle = angle_value(key)
        visible = text.rsplit("</think>", 1)[-1].strip()
        heading = re.search(r"(?:^|\n)\s*\*\*Final Answer:\*\*\s*(.+)\Z", visible, re.S)
        if not box and heading:
            box = final_box(heading[1])

        if box:
            submitted = angle_value(box)
        else:
            visible = text.rsplit("</think>", 1)[-1].strip()
            marked = re.search(r"\\boxed\{([+-]?\d+(?:\.\d+)?)\}\s*(?:\\\)|\\\]|\$+)?\s*(?:\\[,;:]|~)?\s*(\\text\{(?:degrees?|rad(?:ians?)?)\}|degrees?|rad(?:ians?)?|°|\^\{\\circ\}|\^\\circ)\s*(?:\\\)|\\\]|\$+)?\.?$", visible)
            if visible.count(r"\boxed{") != 1:
                raise ValueError("no unique terminal box")
            if marked:
                submitted = angle_value(marked[1] + marked[2])
            else:
                suffix = re.search(r"\s+(degrees?|rad(?:ians?)?)\.?$", visible)
                inner = final_box(visible[:suffix.start()]) if suffix else None
                if inner is None:
                    raise ValueError("no complete angle")
                submitted = angle_value(inner + " " + suffix[1])
        equal = sp.simplify(key_angle - submitted).is_zero
        if equal is not None:
            return checked("explicit angle", equal)
    except (LarkError, ValueError, NotImplementedError):
        pass
    if box is None:
        try:
            box, text = read_answer(text)
        except ValueError:
            pass
    if box:
        try:
            if key.strip() in (r"\emptyset", r"\varnothing", "∅"):
                return checked("finite set", same_members(read_set(key), read_set(box)))
            named = re.fullmatch(r"\s*\(([a-z],\s*[a-z])\)\s*=\s*(.+)", key)
            if named:
                final = text.rsplit("</think>", 1)[-1].rsplit(r"\boxed{", 1)[0]
                order = re.search(r"(?:ordered pair|only pair|pair)\s+\\\(\(([^()]+)\)\\\)(?: that satisfies the (?:conditions|equation))? is\s*:?\s*(?:\\\(|\\\[|\$+)?\s*$", final, re.I)
                if order and order[1].replace(" ", "") == named[1].replace(" ", ""):
                    left, right = entries(named[2]), entries(box)
                    if left is not None and right is not None:
                        return checked("named coordinates", left == right)
            if r"\begin{" in key:
                return checked("matrix entries", matrix(key) == matrix(box))
            if re.match(r"\s*y\s*=", key):
                return checked("Cartesian line", coefficients(key) == coefficients(box))
            if re.search(r"(?<![a-zA-Z\\])e(?![a-zA-Z])", key):
                return checked("exponential polynomial", sp.expand(exponential(key)-exponential(box)) == 0)
            a, b = polynomial(key), polynomial(box)
            if a[0] == b[0] and a[1] == b[1]:
                return checked("polynomial identity", True)
        except (LarkError, ValueError, NotImplementedError, sp.PolynomialError):
            pass
    for family, reader in (("radical", radicals), ("real solution set", algebra), ("exact function", functions)):
        verdict = reader.classify(key, text, candidate)
        if verdict == "disagreement":
            return verdict
        if verdict in DECISIONS:
            return family
    return "outside independent reader"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("changes", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("baseline_python", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    transitions = json.loads((HERE / "openr1-v020-transitions.json").read_bytes())
    assert transitions["candidate_native_sha256"] == digest(_native.__file__)
    totals = Counter()
    removed = Counter()
    seen = set()
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    shard_id = None
    for line in args.changes.read_bytes().splitlines():
        row = json.loads(line)
        position = (row["shard"], row["row"], row["generation"])
        assert position not in seen
        seen.add(position)
        if position[0] != shard_id:
            shard_id = position[0]
            path = args.directory / Path(manifest["shards"][shard_id]["path"]).name
            questions = list(source(path, ["question_type"]))
        if row["after"] in DECISIONS:
            assert row["before"] not in DECISIONS
            totals[classify(row["key"], row["actual"], row["after"], questions[position[1]])] += 1
        else:
            assert row["before"] in DECISIONS
            removed[row["before"] + " -> " + row["after"]] += 1
    outcomes = dict(development=totals, holdout=heldout(args.directory, args.baseline_python, transitions,
                    classify, HERE / "openr1-v011-replay.json", with_question=True))
    for part, counts in outcomes.items():
        assert counts.total() == sum(n for pair, n in transitions["changed_statuses"][part].items()
                                    if pair.split(" -> ")[1] in DECISIONS)
    report = dict(outcomes=outcomes, withdrawn_development=removed, candidate_native_sha256=digest(_native.__file__),
                  revision=transitions["revision"], reader_versions={p: version(p) for p in ("sympy","mpmath","lark")})
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(outcomes)
    if any(counts["disagreement"] for counts in outcomes.values()):
        raise SystemExit("Independent reader disagreed with a new decision")


if __name__ == "__main__":
    main()
