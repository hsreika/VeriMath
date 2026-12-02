"""Evaluate declared mathematical answer types against a recorded question and answer review."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
import logging
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
from time import perf_counter_ns

from openr1 import DATASET, REVISION
from openr1_choices import SHARDS
from openr1_intervals import endpoint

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


def value(text, kind):
    import sympy as sp
    left, parts, right = components(text)
    values = [endpoint(x) for x in parts]
    assert all(x is not None for x in values)
    if kind == "interval":
        return sp.Interval(*values, left_open=left == "(", right_open=right == ")")
    return (sp.Tuple if kind == "tuple" else sp.FiniteSet)(*values)


def near_miss(text, kind):
    import sympy as sp
    left, parts, right = components(text)
    if kind == "interval":
        if endpoint(parts[0]).is_finite:
            left = "[" if left == "(" else "("
        else:
            right = "]" if right == ")" else ")"
    elif kind == "set":
        left, right = r"\{", r"\}"
        members = {endpoint(x) for x in parts}
        n = next(i for i in range(len(parts)+1) if sp.Integer(i) not in members)
        parts.append(str(n))
    else:
        parts.reverse()
        if all(endpoint(a) == endpoint(b) for a, b in zip(parts, reversed(parts))):
            parts.append("0")
    result = left + ",".join(parts) + right
    assert value(result, kind) != value(text, kind)
    return result


def field_inputs(shards):
    import pyarrow.parquet as pq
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


def controls(field):
    reassigned, perturbed = [], []
    first = [r for r in field if r["id"].endswith("/0")]
    for i, row in enumerate(first):
        kind = row["answer_type"]
        key = value(row["expected"], kind)
        # All generation-zero submissions matched their source key on review.
        assert row["label"]
        donor = next(o for o in first[i+1:] + first[:i] if o["answer_type"] == kind
                     and value(o["expected"], kind) != key)
        reassigned.append(dict(row, actual=donor["actual"], id=row["id"]+"<-"+donor["id"], label=False))
        altered = near_miss(row["expected"], kind)
        perturbed.append(dict(row, actual=r"\boxed{" + altered + "}", label=False))
    return reassigned, perturbed


def measure(engine, workloads):
    if engine == "math-verify":
        from math_verify import parse, verify
        logging.getLogger("math_verify").setLevel(logging.ERROR)
        keys = {}
        def grade(row):
            key, text = row["expected"], row["actual"].strip()
            if key not in keys:
                keys[key] = parse("$"+key.strip()+"$", fallback_mode="no_fallback", parsing_timeout=None)
            if text.startswith("<think>"):
                _, close, text = text.partition("</think>")
                if not close:
                    return None
            parsed = parse(text, fallback_mode="no_fallback", parsing_timeout=None)
            return bool(verify(keys[key], parsed, timeout_seconds=None)) if keys[key] and parsed else None
        ver = version("math-verify")
    else:
        from verimath import Verifier
        typed = engine == "rc13_typed"
        graders = {k: Verifier(completion=True, **({"answer_type": k} if typed else {})) for k in KINDS}
        def grade(row):
            return graders[row["answer_type"]].verify(row["expected"], row["actual"]).equivalent
        ver = version("verimath")
    expected_version = {"math-verify":"0.9.0","rc12_auto":"0.1.0rc12"}.get(engine, "0.1.0rc13")
    assert ver == expected_version
    scores = {}
    timings = []
    for name, rows in workloads.items():
        results = [grade(r) for r in rows]
        scores[name] = results
        if name == "field":
            for _ in range(21):
                start = perf_counter_ns()
                again = [grade(r) for r in rows]
                timings.append(perf_counter_ns() - start)
                assert again == results
    return dict(version=ver, scores=scores, median_ms=statistics.median(timings)/1e6,
                p95_ms=sorted(timings)[19]/1e6, samples_ns=timings)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    native = field_inputs(args.shards)
    reassigned, perturbed = controls(native)
    inputs = dict(field=native, reassigned=reassigned, near_miss=perturbed)
    raw = json.dumps(inputs, ensure_ascii=False).encode()
    report = dict(dataset=DATASET, revision=REVISION, shard_sha256=SHARDS, python=platform.python_version(),
                  platform=platform.platform(), input_sha256=hashlib.sha256(raw).hexdigest(),
                  ids={k:[r["id"] for r in v] for k,v in inputs.items()}, engines={})
    for engine in ("rc12_auto", "rc13_auto", "rc13_typed", "math-verify"):
        interpreter = args.baseline_python if engine == "rc12_auto" else sys.executable
        proc = subprocess.run([str(interpreter), __file__, "--measure", engine],
                              input=raw, capture_output=True, timeout=300)
        if proc.returncode:
            raise RuntimeError(proc.stderr.decode(errors="replace")[-1400:])
        result = json.loads(proc.stdout)
        result["counts"] = {}
        for name, rows in inputs.items():
            counts = Counter()
            for observed, row in zip(result["scores"][name], rows, strict=True):
                label = row["label"]
                if observed is None:
                    outcome = "abstained"
                elif observed == label:
                    outcome = "correct_match" if label else "correct_mismatch"
                else:
                    outcome = "incorrect_credit" if observed else "incorrect_penalty"
                counts[outcome] += 1
            result["counts"][name] = counts
            if engine == "rc13_typed" and (counts["incorrect_credit"] or counts["incorrect_penalty"]):
                raise AssertionError((name, counts))
        report["engines"][engine] = result
        print(engine, json.dumps(result["counts"]), f"median {result['median_ms']:.2f} ms", flush=True)
    args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--measure"]:
        print(json.dumps(measure(sys.argv[2], json.load(sys.stdin.buffer))))
    else:
        main()
