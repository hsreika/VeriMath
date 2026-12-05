"""Check whether every separately boxed value matches the key on multi-box development abstentions."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

from choice_conclusions import partitions
from openr1_compare import digest
from openr1_full import question_id
from openr1_gaps import development_rows
from verimath import Verifier, _native
from verimath.openr1 import _choices


def independent_boxes(visible):
    """Read 2–8 disjoint balanced boxes. Give up on nesting or incomplete answers."""
    values = []
    end = 0
    for match in re.finditer(r"\\boxed\{", visible):
        if match.start() < end or len(values) == 8:
            return []
        depth = 1
        for i in range(match.end(), len(visible)):
            depth += (visible[i] == "{") - (visible[i] == "}")
            if depth == 0:
                end = i + 1
                values.append(visible[match.end():i].strip())
                break
        else:
            return []
    return values if len(values) >= 2 else []


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    revision, paths, development = partitions(args.directory)
    total, selected, all_agree = 0, 0, 0
    graders, by_size, questions = {}, Counter(), set()
    fingerprint = sha256()
    examples = {}
    sample = {"8609e07bb103", "f4170f67bb26", "07797d7c99ab"}
    for shard, path in enumerate(paths):
        for row in development_rows(path, shard, development):
            key = row["answer"]
            total += len(row["generations"])
            for gen, text in enumerate(row["generations"]):
                if text.count(r"\boxed{") < 2:
                    continue
                visible = text.strip()
                if visible.startswith("<think>"):
                    _, close, visible = visible.partition("</think>")
                    if not close:
                        continue
                if visible.count(r"\boxed{") < 2:
                    continue
                choices = _choices(row["problem"], key) if row["question_type"] == "MCQ" else None
                if choices not in graders:
                    graders[choices] = (Verifier(completion=True, choices=choices, workers=1),
                                        Verifier(choices=choices, workers=1))
                complete, strict = graders[choices]
                actual = complete.verify(key, text)
                if actual.equivalent is not None or actual.message != "multiple boxed answers in the final text":
                    continue
                selected += 1
                boxes = independent_boxes(visible)
                if not boxes or not all(strict.verify(key, value).equivalent is True for value in boxes):
                    continue
                all_agree += 1
                by_size[len(boxes)] += 1
                q = question_id(row["problem"]).hex()
                questions.add(q)
                fingerprint.update(f"{shard}:{q}:{gen}:{len(boxes)}\n".encode())
                if q[:12] in sample:
                    examples.setdefault(q, dict(shard=shard, generation=gen, key=key, boxes=boxes))
    if total != 440433 or len(examples) != len(sample):
        raise ValueError("development population or documented witnesses changed")
    args.output.write_text(json.dumps(dict(revision=revision, partition="development",
        generations=total, native_sha256=digest(_native.__file__), multiple_box_abstentions=selected,
        every_box_matches_key=all_agree, by_box_count=by_size, distinct_questions=len(questions),
        selected_sha256=fingerprint.hexdigest(), source_examples=examples), indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
