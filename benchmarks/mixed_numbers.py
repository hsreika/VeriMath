"""Replay all generations of distinct OpenR1 problems with schoolbook mixed-number keys."""
import argparse
from fractions import Fraction
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import sys

from absolute_tolerance import BOX, DIGITS, WRAPPERS, rational
from grade_completions import measure
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS

TEX = re.compile(rf"([+−-]?)({DIGITS})[ \t]*\\[dt]?frac\{{({DIGITS})\}}\{{({DIGITS})\}}")
PLAIN = re.compile(rf"([+−-]?)({DIGITS})[ \t]+({DIGITS})/({DIGITS})")


def mixed(text):
    match = TEX.fullmatch(text.strip()) or PLAIN.fullmatch(text.strip())
    if match:
        sign, whole, numerator, denominator = match.groups()
        if 0 < int(numerator) < int(denominator):
            value = int(whole) + Fraction(int(numerator), int(denominator))
            return -value if sign in ("−", "-") else value
    return None


def submitted_box(text):
    text = text.strip()
    if text.startswith("<think>"):
        reasoning, close, text = text[7:].partition("</think>")
        if not close or "<think>" in reasoning:
            return None
    if "<think>" in text or "</think>" in text or text.count(r"\boxed{") != 1:
        return None
    prefix, _, tail = text.rpartition(r"\boxed{")
    match = BOX.match(r"\boxed{" + tail)
    if not match:
        return None
    suffix = (r"\boxed{" + tail)[match.end():].strip().removesuffix(".").strip()
    for opening, closing in WRAPPERS:
        if opening and prefix.rstrip().endswith(opening):
            return match[1] if suffix == closing else None
    return match[1] if not suffix else None


def field(shards, *, include_problem=False):
    import pyarrow.parquet as pq
    from openr1_import import HOLDOUT

    seen, rows = set(), []
    for path, (shard, digest) in zip(shards, [*enumerate(SHARDS), HOLDOUT], strict=True):
        with path.open("rb") as source:
            if hashlib.file_digest(source, "sha256").hexdigest() != digest:
                raise ValueError(f"unexpected contents of shard {shard}")
        with pq.ParquetFile(path) as table:
            index = -1
            for batch in table.iter_batches(columns=["uuid", "problem", "answer", "generations"], batch_size=64):
                for row in batch.to_pylist():
                    index += 1
                    key = mixed(row["answer"])
                    question = " ".join(row["problem"].split())
                    if key is None or question in seen:
                        continue
                    seen.add(question)
                    for i, text in enumerate(row["generations"]):
                        box = submitted_box(text)
                        value = None if box is None else mixed(box)
                        if value is None and box is not None:
                            value = rational(box)
                        rows.append(dict(id=[shard, index, row["uuid"], i], expected=row["answer"],
                                         actual=text, actual_sha256=hashlib.sha256(text.encode()).hexdigest(),
                                         key=str(key), submitted=None if value is None else str(value),
                                         label=None if value is None else key == value))
                        if include_problem:
                            rows[-1]["problem"] = question
    return rows


def controls(rows):
    cases = []
    for key in dict.fromkeys(row["expected"] for row in rows):
        value = mixed(key)
        for delta in (0, Fraction(1, value.denominator)):
            cases.append(dict(expected=key, actual=r"Final answer: \boxed{" + str(value + delta) + "}",
                              label=delta == 0))
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=3)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--math-verify-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = field(args.shards)
    groups = {"field": rows, "controls": controls(rows)}
    raw = json.dumps(groups, ensure_ascii=False).encode()
    result = dict(dataset=DATASET, revision=REVISION, platform=platform.platform(), cpu=platform.processor(),
                  python=platform.python_version(), input_sha256=hashlib.sha256(raw).hexdigest(),
                  rows=[{k: v for k, v in row.items() if k != "actual"} for row in rows], engines={})
    for name, exe, expected_version in [
        ("rc33_auto", args.baseline_python, "0.1.0rc33"), ("rc34_auto", sys.executable, "0.1.0rc34"),
        ("mixed_number", sys.executable, "0.1.0rc34"), ("math-verify", args.math_verify_python, "0.9.0"),
    ]:
        proc = subprocess.run([str(exe), __file__, "--measure", name], input=raw, capture_output=True, timeout=300)
        if proc.returncode:
            raise RuntimeError(proc.stderr.decode(errors="replace")[-1800:])
        measured = json.loads(proc.stdout)
        assert measured["version"] == expected_version
        result["engines"][name] = measured
        print(name, measured["field"]["counts"], f"{measured['median_ms']:.3f} ms", flush=True)
    engines = result["engines"]
    for group in groups:
        assert engines["rc33_auto"][group] == engines["rc34_auto"][group]
        counts = engines["mixed_number"][group]["counts"]
        assert not any(counts.get(k) for k in ("incorrect_penalty", "incorrect_credit"))
    size = len(groups["controls"]) // 2
    assert size and engines["mixed_number"]["controls"]["counts"] == {"accepted_match": size, "rejected_difference": size}
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--measure"]:
        engine = sys.argv[2]
        groups = json.load(sys.stdin.buffer)
        result = measure(engine, groups, "mixed_number")
        labelled = [row for row in groups["field"] if row["label"] is not None]
        common = measure(engine, {"field": labelled}, "mixed_number")
        result["labelled_timing"] = {k: common[k] for k in ("median_ms", "p95_ms", "samples_ns")}
        print(json.dumps(result))
    else:
        main()
