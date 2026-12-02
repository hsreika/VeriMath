"""Compare extraction on intact model responses and controls with known submissions."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
import logging
import math
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
import tempfile
from time import perf_counter_ns

from jsonl import make_workload
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS

ROOT = Path(__file__).resolve().parents[1]
DECIDED = {"equivalent": True, "not_equivalent": False}


def encoded(rows):
    return b"".join((json.dumps(r, ensure_ascii=False, separators=(",", ":"))+"\n").encode() for r in rows)


def run(command, payload):
    start = perf_counter_ns()
    p = subprocess.run(command, input=payload, capture_output=True, timeout=90)
    elapsed = perf_counter_ns() - start
    results = [json.loads(line) for line in p.stdout.splitlines()]
    summary = json.loads(p.stderr)
    if p.returncode not in (0, 2) or summary["invalid_records"] or summary["rows"] != len(results):
        raise RuntimeError(f"incomplete run for {command}")
    return results, elapsed


def score(label, observed):
    if label is None:
        return {True: "credit_without_submission", False: "penalty_without_submission",
                None: "correct_abstention"}[observed]
    if observed is None:
        return "abstained_on_submission"
    if label == observed:
        return "correct_match" if label else "correct_mismatch"
    return "incorrect_credit" if observed else "incorrect_penalty"


def controls(shard_rows):
    """Keep authentic closed reasoning blocks and independently assign the final response."""
    rows = []
    selected = []
    for r in shard_rows:
        source = r["actual"].strip()
        key = r["expected"].strip()
        if not source.startswith("<think>") or not re.fullmatch(r"-?[0-9]{1,9}", key):
            continue
        body, close, _ = source.partition("</think>")
        if not close or "<think>" in body[7:] or len(body.encode()) > 64000:
            continue
        selected.append(r["id"])
        wrong = str(int(key) + 1)
        box = rf"$\boxed{{{key}}}$."
        variants = [
            ("declared_match", f"Final answer: {key}", True),
            ("declared_mismatch", f"Final answer: {wrong}", False),
            ("boxed_match", f"Final answer: {box}", True),
            ("rejected", f"Do not submit {box}", None),
            ("bound", f"An upper bound is {box}", None),
            ("conflict", f"Final answer: {wrong}\nFinal answer: {box}", None),
        ]
        for kind, ending, label in variants:
            rows.append(dict(id=f"{r['id']}/{kind}", expected=key, actual=body+close+"\n"+ending, label=label))
        if len(selected) == 64:
            return rows, selected
    raise ValueError("expected 64 eligible integer keys with complete reasoning per shard")


def upstream(rows):
    from math_verify import parse, verify
    logging.getLogger("math_verify").setLevel(logging.ERROR)
    keys, counts = {}, Counter()
    for row in rows:
        key = row["expected"]
        if key not in keys:
            keys[key] = parse("$"+key+"$", fallback_mode="no_fallback", parsing_timeout=None)
        # Identical, known closed leading reasoning blocks for these controlled responses.
        submitted = row["actual"].partition("</think>")[2].strip()
        parsed = parse(submitted, fallback_mode="no_fallback", parsing_timeout=None)
        result = bool(verify(keys[key], parsed, timeout_seconds=None)) if parsed else None
        counts[score(row["label"], result)] += 1
    return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=2, type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if version("verimath") != "0.1.0rc12":
        raise ValueError("expected the RC12 candidate wheel")
    baseline = str(args.baseline_python.absolute())
    old_version = subprocess.check_output([baseline, "-Ic",
        "from importlib.metadata import version; print(version('verimath'))"], text=True).strip()
    if old_version != "0.1.0rc11":
        raise ValueError("expected the RC11 wheel")
    engines = {"rc11": [baseline, "-Im", "verimath", "batch", "--completion"],
               "rc12": [sys.executable, "-Im", "verimath", "batch", "--completion"],
               "final_line": [sys.executable, "-Im", "verimath", "batch", "--final-line"]}
    field, challenge, cohorts, selections = [], [], [], []
    with tempfile.TemporaryDirectory() as temp:
        for i, shard in enumerate(args.shards):
            path = Path(temp, "rows.jsonl")
            make_workload(shard, path, 1024, i)
            data = path.read_bytes()
            rows = list(map(json.loads, data.splitlines()))
            cohorts.append(dict(shard=i, shard_sha256=SHARDS[i], rows=len(rows), input_sha256=hashlib.sha256(data).hexdigest()))
            added, ids = controls(rows)
            challenge.extend(added)
            selections.append(ids)
            field.extend(rows)
    expected_ids = [r["id"] for r in field]
    payload = encoded(field)
    times = {name: [] for name in engines}
    verdicts = {}
    names = list(engines)
    for step in range(22):
        shift = step % len(names)
        for name in names[shift:] + names[:shift]:
            rows, duration = run(engines[name], payload)
            if [r["id"] for r in rows] != expected_ids:
                raise RuntimeError("field IDs or order changed")
            if step == 0:
                verdicts[name] = rows
            elif rows != verdicts[name]:
                raise RuntimeError(f"field verdict changed for {name}")
            if step:
                times[name].append(duration)
    counts = {name: Counter(r["result"]["status"] for r in rows) for name, rows in verdicts.items()}
    changes = []
    for old, new in zip(verdicts["rc11"], verdicts["rc12"]):
        a, b = old["result"]["status"], new["result"]["status"]
        if a != b and (a in DECIDED or b in DECIDED):
            changes.append(dict(id=old["id"], before=a, after=b))
    authored = json.loads((ROOT/"fixtures/completions.json").read_bytes())
    challenge_results, fixture_results = {}, {}
    for name, command in engines.items():
        for cases, report in ((authored, fixture_results), (challenge, challenge_results)):
            inputs = [{k: case[k] for k in ("id", "expected", "actual", "choices") if k in case}
                      for case in cases]
            rows, _ = run(command, encoded(inputs))
            labels = "label" if report is challenge_results else ("final_line" if name == "final_line" else "completion")
            if [r["id"] for r in rows] != [r["id"] for r in cases]:
                raise RuntimeError("challenge IDs or order changed")
            report[name] = Counter(score(case[labels], DECIDED.get(r["result"]["status"])) for case, r in zip(cases, rows))
            if name != "rc11" and set(report[name]) - {"correct_match", "correct_mismatch", "correct_abstention"}:
                raise AssertionError(report[name])
    challenge_results["math_verify"] = upstream(challenge)
    timing = {name: dict(median_ms=statistics.median(samples)/1e6,
                          p95_ms=sorted(samples)[math.ceil(.95*len(samples))-1]/1e6, samples_ns=samples)
              for name, samples in times.items()}
    report = dict(dataset=DATASET, revision=REVISION, cohorts=cohorts, field=counts, field_changes=changes,
                  selected_ids=selections, authored=fixture_results, controlled=challenge_results,
                  control_input_sha256=hashlib.sha256(encoded(challenge)).hexdigest(), timing=timing,
                  baseline=old_version, candidate=version("verimath"), math_verify=version("math-verify"),
                  python=platform.python_version(), platform=platform.platform())
    args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf8")
    for name in engines:
        decided = sum(counts[name][s] for s in DECIDED)
        print(f"{name:10} {decided:4}/2048 field decisions; median {timing[name]['median_ms']:.2f} ms")
    for name, result in challenge_results.items():
        print(f"{name:10} {dict(result)}")


if __name__ == "__main__":
    main()
