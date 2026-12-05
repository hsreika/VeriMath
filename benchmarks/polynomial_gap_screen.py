"""Screen the frozen development partition for exact named identities and scalar extraction gaps."""
import argparse
from collections import Counter
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re

from lark.exceptions import LarkError
import sympy as sp
from verimath import Verifier, _native

from choice_conclusions import graded_rows, partitions
from named_polynomials import polynomial
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from radicals import final_box
from variable_gap_screen import parameter


@lru_cache(maxsize=4096)
def bounded_polynomial(text):
    if len(text) > 180 or not parameter(text):
        return None
    try:
        symbol, poly = polynomial(text)
        if 2 <= poly.degree() <= 32:
            return symbol, poly
    except (LarkError, ValueError, TypeError, sp.PolynomialError, sp.CoercionFailed):
        pass
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    revision, paths, dev = partitions(args.directory)
    counts, letters, reasons = Counter(), Counter(), Counter()
    identities, scalar_prompts = set(), set()
    fingerprint = sha256()
    strict = Verifier(workers=1, cache_size=0)
    # Use small signed integers for the scalar probe so a second implementation
    # can compare their values without making any interpretation of prose.
    integer = re.compile(r"[+-]?[0-9]{1,18}")
    for shard, row, gen, response, choices, grader, status in graded_rows(paths, dev):
        counts["generations"] += 1
        if status in DECISIONS:
            counts["definitive"] += 1
            continue
        if choices:
            continue
        key = row["answer"].strip()
        poly = bounded_polynomial(key)
        if poly is None and not integer.fullmatch(key):
            continue
        box = final_box(response)
        if box is None:
            continue
        box = box.strip()
        q = question_id(row["problem"]).hex()
        if poly and bounded_polynomial(box) == poly:
            counts["matching_polynomial_box"] += 1
            letters[poly[0]] += 1
            identities.add(q)
            fingerprint.update(f"{shard}:{q}:{gen}:poly\n".encode())
        if integer.fullmatch(key) and integer.fullmatch(box):
            same = int(key) == int(box)
            if strict.verify(key, box).equivalent is not same:
                raise ValueError("independent integer check disagrees")
            counts["matching_integer_box" if same else "different_integer_box"] += 1
            scalar_prompts.add(q)
            reasons[grader.verify(key, response).message] += 1
            fingerprint.update(f"{shard}:{q}:{gen}:integer:{same}\n".encode())
    if counts["generations"] != 440433:
        raise ValueError("development partition size changed")
    report = dict(dataset_revision=revision, partition="development", native_sha256=digest(_native.__file__),
                  counts=counts, named_polynomial_prompts=len(identities), by_parameter=letters,
                  integer_prompts=len(scalar_prompts), integer_completion_diagnostics=dict(reasons.most_common()),
                  locators_sha256=fingerprint.hexdigest())
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
