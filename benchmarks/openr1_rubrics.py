"""Pinned question selection and independent labels for the OpenR1 Dataset adapter study."""
from collections import Counter
from fractions import Fraction
import hashlib
import json
from pathlib import Path
from random import Random
import re

import pyarrow.parquet as pq


MARKERS = [re.compile(p, re.M) for p in (
    r"^[ \t]*\(([A-F])\)[ \t]+", r"^[ \t]*([A-F])[:.)][ \t]+",
    r"^[ \t]*([A-F])[ \t]+", r"\\textbf\{\(([A-F])\)\s*\}",
)]
SHARDS = ("fc09ca74674fdb9b2586b562ec494b94a80b90a899e3550492b952a213e7e7aa",
          "9c3aa4f99ccc3c3a9a3ca7e9da5d88335fc4a062e1f2972d9099b7cacf56b7ea")


def choices_for(row):
    if row["question_type"] != "MCQ" or not re.fullmatch("[A-F]", row["answer"].strip()):
        return None
    alphabets = {"".join(sorted(pattern.findall(row["problem"]))) for pattern in MARKERS}
    eligible = alphabets.intersection({"ABCD", "ABCDE", "ABCDEF"})
    if len(eligible) == 1:
        labels = eligible.pop()
        if row["answer"].strip() in labels:
            return labels
    return None


def terminal_label(completion, labels):
    """Read the submitted identifier independently, including inline final boxes."""
    text = completion.strip()
    if text.startswith("<think>"):
        _, closed, text = text.partition("</think>")
        if not closed:
            return None
    text = text.strip()
    if text.count(r"\boxed{") == 1:
        head, tail = text.split(r"\boxed{")
        tail = tail.strip().removesuffix(".").strip()
        for left, right in ((r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")):
            if tail.endswith(right):
                if not head.rstrip().endswith(left):
                    return None
                tail = tail[:-len(right)].rstrip()
                break
        if not tail.endswith("}"):
            return None
        label = tail[:-1].strip()
    elif r"\boxed{" not in text and text:
        line = text.splitlines()[-1].strip()
        label = re.sub(r"^(?:(?:final )?answer:|final:|the (?:final |correct )?answer is\b:?)\s*",
                       "", line, flags=re.I).rstrip(".").strip()
        for left, right in (("$$", "$$"), ("$", "$"), (r"\(", r"\)"), (r"\[", r"\]")):
            if label.startswith(left) and label.endswith(right):
                label = label[len(left):-len(right)].strip()
                break
    else:
        return None
    label = re.sub(r"^\\(?:text|mathrm|textbf)\{\s*([^{}]+?)\s*\}$", r"\1", label)
    label = re.sub(r"^\(\s*([A-Z])\s*\)$", r"\1", label)
    return label if len(label) == 1 and label in labels else None
DIGITS = r"[0-9]{1,12}"
NUMBER = rf"[+-]?(?:{DIGITS}(?:\.{DIGITS})?|\.{DIGITS})"
FRACTION = re.compile(rf"([+-]?)\\[dt]?frac\s*\{{\s*([+-]?{DIGITS})\s*\}}\s*\{{\s*([+-]?{DIGITS})\s*\}}")
BOX = re.compile(r"\\boxed\{([^{}]*(?:\{[^{}]*\}[^{}]*){0,2})\}")
WRAPPERS = (("$$", "$$"), ("$", "$"), (r"\[", r"\]"), (r"\(", r"\)"), ("", ""))
LEAD = re.compile(r"(?:(?:thus|so|hence|therefore),\s*)?(?:the (?:final |correct )?answer is|final answer:|answer:|final:)", re.I)


def rational(text):
    text = text.strip().replace("−", "-")
    for left, right in WRAPPERS[:-1]:
        if text.startswith(left) and text.endswith(right):
            text = text[len(left):-len(right)].strip()
            break
    if re.fullmatch(NUMBER, text):
        return Fraction(text)
    fraction = FRACTION.fullmatch(text)
    if fraction:
        sign, n, d = fraction.groups()
        if int(d):
            return Fraction(int(n) * (-1 if sign == "-" else 1), int(d))
    slash = re.fullmatch(rf"([+-]?{DIGITS})\s*/\s*([+-]?{DIGITS})", text)
    if slash and int(slash[2]):
        return Fraction(int(slash[1]), int(slash[2]))
    return None


def terminal_box(completion):
    text = completion.strip()
    if text.startswith("<think>"):
        thinking, close, text = text[7:].partition("</think>")
        if not close or "<think>" in thinking:
            return None
    if "<think>" in text or "</think>" in text or text.count(r"\boxed{") != 1:
        return None
    prefix, _, tail = text.rpartition(r"\boxed{")
    if len(tail) > 150:
        return None
    match = BOX.match(r"\boxed{" + tail)
    if not match:
        return None
    suffix = (r"\boxed{" + tail)[match.end():].strip().removesuffix(".").strip()
    for opening, closing in WRAPPERS:
        if suffix != closing or not prefix.rstrip().endswith(opening):
            continue
        if not opening and prefix.rstrip().endswith(("$", r"\[", r"\(")):
            continue
        before = prefix.rstrip().removesuffix(opening) if opening else prefix
        if opening in ("$", "$$") and before.endswith("$"):
            continue
        last = before.rsplit("\n", 1)[-1].strip()
        if not last or LEAD.fullmatch(last):
            return match[1]
    return None


def submission(completion):
    box = terminal_box(completion)
    return rational(box) if box is not None else None


def endpoint(text):
    import sympy as sp
    value = text.strip().replace("−", "-")
    if re.fullmatch(r"[+-]?(?:\\infty|∞|inf)", value):
        return -sp.oo if value.startswith("-") else sp.oo
    if re.fullmatch(r"[+-]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)", value):
        return sp.Rational(value)
    quotient = re.fullmatch(r"([+-]?[0-9]+)\s*/\s*([0-9]+)", value)
    if quotient and int(quotient[2]):
        return sp.Rational(int(quotient[1]), int(quotient[2]))
    fraction = re.fullmatch(r"([+-]?)\\(?:d|t)?frac\s*\{([+-]?[0-9]+)\}\s*\{([0-9]+)\}", value)
    if fraction and int(fraction[3]):
        return (-1 if fraction[1] == "-" else 1) * sp.Rational(int(fraction[2]), int(fraction[3]))
    return None
ROOT = Path(__file__).resolve().parents[1]
KINDS = ("tuple", "set", "interval")


def components(text):
    text = text.strip().replace(r"\left", "").replace(r"\right", "").strip()
    if text.startswith(r"\{") and text.endswith(r"\}"):
        return "{", text[2:-2].split(","), "}"
    return text[:1], text[1:-1].split(","), text[-1:]


def shortlist(row):
    key = row["answer"].strip()
    if row["question_type"] == "MCQ" or not key or len(key) > 140:
        return None
    # Eligibility is based entirely on the problem and its reference.
    trimmed = key.replace(r"\left", "").replace(r"\right", "").strip()
    if len(trimmed) > 100:
        return None
    opening, parts, closing = components(key)
    cue = " ".join(row["problem"].split())[-330:]
    if opening == "{" and closing == "}":
        kind = "set"
    elif (opening, closing) in (("(", ")"), ("[", "]")):
        if opening == "(" and re.search(r"\bordered (pair|triple)|\bcoordinates?\b|\bvector\b", cue, re.I):
            kind = "tuple"
        elif re.search(r"\b(range|interval|domain|solution set|set of .*? values)\b", cue, re.I):
            kind = "interval"
        else:
            return None
    else:
        return None
    if not 1 <= len(parts) <= 5 or (kind == "interval" and len(parts) != 2):
        return None
    return kind if all(endpoint(x) is not None for x in parts) else None


def field_inputs(shards):
    review = json.loads((ROOT/"benchmarks/answer-types-review.json").read_bytes())
    selections = {r["id"]: r for r in review}
    assert len(selections) == len(review)
    field = []
    for i, path in enumerate(shards):
        with path.open("rb") as file:
            assert hashlib.file_digest(file, "sha256").hexdigest() == SHARDS[i]
        counts, chosen = Counter(), []
        cols = ["uuid", "answer", "question_type", "problem", "generations"]
        with pq.ParquetFile(path) as pf:
            for batch in pf.iter_batches(columns=cols, batch_size=64):
                for row in batch.to_pylist():
                    kind = shortlist(row)
                    if kind is None or counts[kind] >= 9:
                        continue
                    counts[kind] += 1
                    item = selections[row["uuid"]]
                    assert (i, kind) == (item["shard"], item["answer_type"])
                    chosen.append(row["uuid"])
                    if "exclude" in item:
                        continue
                    for j, (actual, label) in enumerate(zip(row["generations"], item["key_matches_submission"], strict=True)):
                        field.append(dict(id=f"{row['uuid']}/{j}", expected=row["answer"], actual=actual,
                                          answer_type=kind, label=label))
                if all(counts[k] == 9 for k in KINDS):
                    break
        assert chosen == [r["id"] for r in review if r["shard"] == i]
    return field
UNITS = {
    "minutes": ("min", "h"),
    "hours": ("h", "min"),
    "seconds": ("s", "min"),
    "days": ("d", "h"),
    "meters": ("m", "cm"),
    "kilometers": ("km", "m"),
    "centimeters": ("cm", "mm"),
    "grams": ("g", "kg"),
    "kilograms": ("kg", "g"),
    "millimeters": ("mm", "m"),
    "liters": ("L", "mL"),
    "milliliters": ("mL", "L"),
}
REQUEST = re.compile(r"\bhow many\s+(" + "|".join(UNITS) + r")\b", re.IGNORECASE)
MINUTE_KEYS = {
    (1, 1923): ("a1054bcf-0826-5e8a-9f8b-d166ab3c8ba2", 24),
    (1, 4016): ("43275214-7860-5211-9886-67d4229b047c", 90),
}
BASIN = "b6b58e12-"


def unit_cases(shards):

    selected, seen = [], set()
    basin = None
    for shard, (path, expected_digest) in enumerate(zip(shards, SHARDS, strict=True)):
        with path.open("rb") as source:
            if hashlib.file_digest(source, "sha256").hexdigest() != expected_digest:
                raise ValueError(f"unexpected contents of shard {shard}")
        index = -1
        with pq.ParquetFile(path) as table:
            for batch in table.iter_batches(
                columns=["uuid", "problem", "answer", "generations"], batch_size=64
            ):
                for row in batch.to_pylist():
                    index += 1
                    if (
                        basin is None
                        and (row["uuid"] or "").startswith(BASIN)
                        and row["answer"] == "45"
                    ):
                        for gen, text in enumerate(row["generations"]):
                            if (
                                submission(text) == Fraction(3, 4)
                                and "hours" in text.split("</think>")[-1]
                            ):
                                basin = (row["uuid"], shard, index, gen, text)
                                break
                    question = " ".join(row["problem"].split())
                    if question in seen:
                        continue
                    if (shard, index) in MINUTE_KEYS:
                        uuid, key = MINUTE_KEYS[shard, index]
                        assert row["uuid"] == uuid and row["answer"] == str(key) + r" \text{ minutes}"
                        word = "minutes"
                    else:
                        matches = REQUEST.findall(question)
                        key = rational(row["answer"])
                        if len(matches) != 1 or key is None:
                            continue
                        word = matches[0].lower()
                    for gen, text in enumerate(row["generations"]):
                        value = submission(text)
                        if value is None:
                            continue
                        seen.add(question)
                        unit, alternative = UNITS[word]
                        selected.append(
                            {
                                "id": row["uuid"],
                                "index": index,
                                "shard": shard,
                                "generation": gen,
                                "reference": row["answer"],
                                "key": Fraction(key),
                                "value": value,
                                "text": text,
                                "unit": unit,
                                "alternative": alternative,
                            }
                        )
                        break
    assert basin is not None
    return selected, basin


def records(shards):
    field = field_inputs(shards)
    for row in unit_cases(shards)[0]:
        field.append(
            {
                "id": f"unit/{row['shard']}/{row['index']}/{row['generation']}",
                "expected": row["reference"],
                "actual": row["text"],
                "unit": row["unit"],
                "label": row["key"] == row["value"],
            }
        )
    for i, path in enumerate(shards):
        chosen = 0
        index = -1
        with pq.ParquetFile(path) as table:
            for batch in table.iter_batches(
                columns=["uuid", "question_type", "problem", "answer", "generations"], batch_size=64
            ):
                for row in batch.to_pylist():
                    index += 1
                    actual, expected = row["generations"][0], row["answer"]
                    if i == 0 and index == 9743:
                        assert (
                            row["uuid"] == "7abe1771-844b-5ee4-ad87-119d7f875109"
                            and "0.01" in row["problem"]
                        )
                        delta = abs(rational(expected) - submission(actual))
                        assert delta == Fraction(11, 2500)
                        field.append(
                            {
                                "id": "tolerance/0/9743/0",
                                "expected": expected,
                                "actual": actual,
                                "abs_tol": "0.01",
                                "label": delta <= Fraction("0.01"),
                            }
                        )
                    if (
                        chosen < 32
                        and (labels := choices_for(row))
                        and (val := terminal_label(actual, labels))
                    ):
                        field.append(
                            {
                                "id": f"choices/{i}/{index}/0",
                                "expected": expected,
                                "actual": actual,
                                "choices": labels,
                                "label": val == expected.strip(),
                            }
                        )
                        chosen += 1
                if chosen == 32 and (i == 1 or index >= 9743):
                    break
        assert chosen == 32
    assert len(field) == 169
    Random(317).shuffle(field)
    return field
