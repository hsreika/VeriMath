"""Check independently named rational values in development responses with several boxes."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import re

from choice_conclusions import partitions
from openr1_compare import DECISIONS, digest
from openr1_full import question_id
from openr1_gaps import development_rows
from verimath import Verifier, _native


NAME = r"[a-df-hj-z]"
NUMERAL = r"[+-]?(?:\\[dt]?frac\{-?\d+\}\{\d+\}|\d+/\d+|\d+(?:\.\d+)?)"
KEY_FIELD = re.compile(rf"\s*({NAME})\s*=\s*({NUMERAL})\s*")
BOX_FIELD = re.compile(
    rf"\\boxed\{{\s*({NAME})\s*=\s*({NUMERAL})\s*\}}"
    rf"|(?<![\w\\])({NAME})\s*=\s*\\boxed\{{\s*({NUMERAL})\s*\}}"
)
PARTS = re.compile(r"\(1\).{0,8000}?\(2\)|\(a\).{0,8000}?\(b\)|\(i\).{0,8000}?\(ii\)", re.I | re.S)


def rational(text):
    if len(text) > 128:
        raise ValueError("numeral outside the screen")
    tex = re.fullmatch(r"([+-]?)\\[dt]?frac\{(-?\d+)\}\{(\d+)\}", text)
    if tex:
        value = Fraction(int(tex[2]), int(tex[3]))
        return -value if tex[1] == "-" else value
    return Fraction(text)


def record(fields):
    values = {}
    for name, numeral in fields:
        if name in values or len(values) == 8:
            return None
        try:
            values[name] = rational(numeral)
        except (ValueError, ZeroDivisionError):
            return None
    return values if len(values) >= 2 else None


def key_record(text):
    if "=" not in text or "," not in text:
        return None
    fields = []
    for part in text.split(","):
        match = KEY_FIELD.fullmatch(part)
        if match is None:
            return None
        fields.append(match.groups())
    return record(fields)


def inspect(text, expected):
    visible = text.lstrip()
    if visible.startswith("<think>"):
        _, end, visible = visible.partition("</think>")
        if not end:
            return "unfinished reasoning", None
    boxes = visible.count(r"\boxed{")
    if boxes < 2:
        return "fewer than two visible boxes", None
    fields = [(m[1] or m[3], m[2] or m[4]) for m in BOX_FIELD.finditer(visible)]
    actual = record(fields)
    if not actual or actual.keys() != expected.keys():
        return "fields missing, repeated or outside key", None
    relation = "same values" if actual == expected else "different values"
    shape = "all boxes named" if len(fields) == boxes else "additional unassigned boxes"
    return f"{shape} / {relation}", actual


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    revision, paths, dev = partitions(args.directory)
    grader = Verifier(completion=True, workers=1)
    total, eligible, original = 0, 0, Counter()
    shapes, locations, prompts = Counter(), sha256(), set()
    question_markers = Counter()
    witnesses = {}
    sampled = set()
    for shard, path in enumerate(paths):
        for row in development_rows(path, shard, dev):
            total += len(row["generations"])
            key = row["answer"]
            fields = key_record(key)
            if fields is None:
                continue
            # An assignment key cannot satisfy the dataset's single-choice key grammar.
            for generation, text in enumerate(row["generations"]):
                eligible += 1
                before = grader.verify(key, text).status
                original[before] += 1
                if before in DECISIONS:
                    continue
                shape, actual = inspect(text, fields)
                shapes[shape] += 1
                if actual is None:
                    continue
                prompt = question_id(row["problem"]).hex()
                prompts.add(prompt)
                body_hash = sha256(text.encode()).hexdigest()
                locations.update(f"{shard}:{prompt}:{generation}:{body_hash}:{shape}\n".encode())
                if shape == "all boxes named / same values":
                    marker = "paired part markers" if PARTS.search(row["problem"]) else "no paired part markers"
                    question_markers[marker] += 1
                if shape not in sampled or prompt.startswith(("502ff1d8d3e1", "a7c3a3138fdb")):
                    sampled.add(shape)
                    if prompt not in witnesses:
                        witnesses[prompt] = dict(
                            shard=shard, generation=generation, text_sha256=body_hash, shape=shape,
                            key={k: str(v) for k, v in fields.items()},
                            boxed={k: str(v) for k, v in actual.items()},
                        )
    if total != 440433:
        raise ValueError("development partition size changed")
    report = dict(revision=revision, partition="development", generations=total, native_sha256=digest(_native.__file__),
                  eligible=eligible, original_status=original, shape=shapes, field_complete_prompts=len(prompts),
                  equal_named_question_markers=question_markers, locations_sha256=locations.hexdigest(),
                  witnesses=witnesses)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
