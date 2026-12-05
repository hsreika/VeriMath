"""Measure agreement on individually parsed entries of otherwise ambiguous parenthesized records."""
import argparse
from collections import Counter
from fractions import Fraction
from functools import lru_cache
from hashlib import sha256
from itertools import combinations, permutations
import json
from pathlib import Path
import re

from verimath import _native

from choice_conclusions import graded_rows, partitions
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from radicals import exact_latex, final_box


# The finite screen excludes nested tuples, named records and embedded text.
# Preserve the outer delimiters rather than erasing arbitrary TeX layout.
PAIR = re.compile(r"\(([^,()]{1,60}(?:,[^,()]{1,60}){1,7})\)")
SIZED = re.compile(r"\\left\s*\(([^,()]{1,60}(?:,[^,()]{1,60}){1,7})\\right\s*\)")


NAMED_LEFT = re.compile(r"^\s*(?:\\left)?\(\s*([a-z](?:\s*,\s*[a-z]){1,5})"
                        r"\s*(?:\\right)?\)\s*=\s*")


@lru_cache(maxsize=8192)
def entries(text):
    text = text.strip()
    match = PAIR.fullmatch(text) or SIZED.fullmatch(text)
    if not match:
        return None
    values = []
    for field in match[1].split(","):
        field = field.strip()
        if re.fullmatch(r"[+-]?[0-9]{1,6}", field):
            value = int(field)
        else:
            value = exact_latex(field, allow_pi=True)
        if value is None:
            return None
        values.append(value)
    return tuple(values)


def independent_examples():
    # These are exact witnesses for the source-level review of three tasks.
    triple = (Fraction(1), Fraction(3), Fraction(1, 3))
    solutions = set(permutations(triple))
    assert all(sum(p) == sum(1/x for x in p) == Fraction(13, 3)
               and p[0]*p[1]*p[2] == 1 for p in solutions)
    witnesses = [(225, 5), (100352, 2240)]
    assert all(x*x - 2*x - 2007*y*y == 0 for x, y in witnesses)
    polygon = [(1, 0), (Fraction(3, 5), Fraction(4, 5)),
               (-1, 0), (Fraction(-3, 5), Fraction(-4, 5))]
    def distance_squared(a, b):
        return sum((x-y)**2 for x, y in zip(a, b, strict=True))
    assert all(x*x+y*y == 1 for x, y in polygon)
    assert distance_squared(polygon[0], polygon[1]) != distance_squared(polygon[1], polygon[2])
    assert sum(distance_squared(a, b) for a, b in combinations(polygon, 2)) == 16
    return dict(diophantine_witnesses=witnesses, symmetric_real_solutions=len(solutions),
                nonregular_quadrilateral_squared_distance_sum=16)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    revision, paths, dev = partitions(args.directory)
    counts, arities, prompts = Counter(), Counter(), {}
    fingerprint = sha256()
    named_keys = Counter()
    for shard, row, gen, response, choices, _, status in graded_rows(paths, dev):
        counts["generations"] += 1
        if status in DECISIONS:
            counts["decided"] += 1
            continue
        if choices:
            continue
        key = row["answer"]
        left = entries(key)
        names = NAMED_LEFT.match(key)
        if left is None and names is None:
            continue
        box = final_box(response)
        if names:
            named_keys["named_left_side"] += 1
            if box and NAMED_LEFT.match(box):
                named_keys["named_left_side_in_box"] += 1
            elif box and box.lstrip().startswith(("(", r"\left(")):
                named_keys["parenthesized_box_without_named_left_side"] += 1
        if left is None or box is None:
            continue
        right = entries(box)
        # Equality of canonical exact numbers is sufficient. Noncanonical
        # identities the independent parser cannot establish are uncounted.
        if left != right:
            continue
        q = question_id(row["problem"]).hex()
        arities[len(left)] += 1
        prompts.setdefault(len(left), set()).add(q)
        fingerprint.update(f"{shard}:{q}:{gen}:{len(left)}\n".encode())
    if counts["generations"] != 440433:
        raise ValueError("development partition size changed")
    report = dict(dataset_revision=revision, partition="development", native_sha256=digest(_native.__file__),
                  counts=counts, named_reference_screen=named_keys, equal_terminal_entries_by_arity=arities,
                  distinct_prompts_by_arity={k: len(v) for k, v in prompts.items()},
                  locators_sha256=fingerprint.hexdigest(), source_witnesses=independent_examples())
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
