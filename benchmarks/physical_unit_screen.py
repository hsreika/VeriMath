"""Measure the effect of supplying a unit hint on previously undecided development generations."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

from choice_conclusions import graded_rows, partitions
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from verimath import Verifier, _native


WORD = (r"(?:[µμ]m|[mkdc]?m|[mk]?g|min|ms|s|h|d|(?:micro|milli|centi|deci|kilo)?met(?:er|re)s?"
        r"|(?:milli|kilo)?grams?|(?:milli)?seconds?|minutes?|hours?|days?)")
UNIT = r"(?:square |cubic )?"+WORD+r"(?:\s*(?:/| per )\s*"+WORD+r")?(?:[²³]|\^[23]|\^\{[23]\})?"
SUFFIX = re.compile(r"(?:\\(?:text|mathrm)\{\s*~?\s*("+UNIT+r")\s*\}(\^\{[23]\})?|(?<![a-zA-Z])("+UNIT+r"))\s*$")


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("directory", type=Path)
    args.add_argument("--output", type=Path, required=True)
    opts = args.parse_args()
    revision, paths, dev = partitions(opts.directory)
    graders, questions, counts, fingerprint = {}, set(), Counter(), sha256()
    generations = 0
    for shard, row, gen, text, choices, _, before in graded_rows(paths, dev):
        generations += 1
        if choices or before in DECISIONS:
            continue
        key = row["answer"].strip()
        m = SUFFIX.search(key)
        if not m or not key[:m.start()].strip():
            continue
        label = (m[1] or m[3]) + (m[2] or "")
        if label not in graders:
            try:
                graders[label] = Verifier(completion=True, unit=label, require_unit=True)
            except ValueError:
                graders[label] = None
        if graders[label] is None:
            continue
        status = graders[label].verify(key, text).status
        if status in DECISIONS:
            q = question_id(row["problem"]).hex()
            counts[status] += 1
            questions.add(q)
            fingerprint.update(f"{shard}:{q}:{gen}:{label}:{status}\n".encode())
    if generations != 440433:
        raise ValueError("unexpected development population")
    opts.output.write_text(json.dumps(dict(dataset_revision=revision, partition="development",
        generations=generations, native_sha256=digest(_native.__file__), hypothetical=counts,
        distinct_questions=len(questions), selected_sha256=fingerprint.hexdigest()), indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
