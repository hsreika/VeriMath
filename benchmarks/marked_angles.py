"""Measure exact marked angles and replay the first development questions with a degree-marked key."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
from random import Random
import re
import subprocess
import sys

from logarithms import grade_completions
from openr1_full import source
from radicals import final_box

HERE = Path(__file__).resolve().parent


def corpus():
    rows = []
    for turn in map(Fraction, ("-3/2", "-1/6", "-1/360", "0", "1/12", "1/8", "3/4", "13/6")):
        deg = 360 * turn
        left = rf"{deg.numerator}^{{\circ}}"
        assert deg.denominator == 1
        for delta in (0, 1):
            q = 2 * (turn + delta)
            rows.append((left, rf"\frac{{{q.numerator}\pi}}{{{q.denominator}}}\,\mathrm{{rad}}", delta == 0))
            rows.append((left, rf"{deg + delta}^\circ", delta == 0))
    Random(360).shuffle(rows)
    return rows


def final_degrees(text):
    body = final_box(text)
    if body is not None:
        m = re.fullmatch(r"(\d+)\s*(?:°|\^\{\\circ\}|\^\\circ)", body.strip())
        if m:
            return int(m[1])
    # A separate word labels a box inside a complete inline math span.
    visible = text.split("</think>")[-1]
    if visible.count(r"\boxed{") == 1:
        m = re.search(r"\\\(\\boxed\{(\d+)\}\\\)\s+degrees\.?\s*$", visible)
        if m:
            return int(m[1])
    return None


def replay(shard, previous):
    manifest = json.loads((HERE/"openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        assert file_digest(stream, "sha256").hexdigest() == manifest["shards"][0]["sha256"]
    locators, pairs = [], []
    for i, row in enumerate(islice(source(shard, ["answer", "generations"]), 2048)):
        if re.search(r"\\circ|°", row["answer"]):
            for g, text in enumerate(row["generations"]):
                locators.append((i, g))
                pairs.append((row["answer"], text))
    old = json.loads(subprocess.check_output(
        [previous, HERE/"logarithms.py", "--grade-completions"], input=json.dumps(pairs).encode()))
    new = grade_completions(pairs)
    # Derivations from the original geometry questions are in marked-angles.md.
    question_angles = {170: 30, 472: 90, 813: 60, 1259: 90}
    rows = []
    for (i, g), (key, text), before, after in zip(locators, pairs, old["statuses"], new["statuses"], strict=True):
        item = dict(row=i, generation=g, before=before, after=after)
        if after in ("equivalent", "not_equivalent"):
            number = final_degrees(text)
            key_number = re.fullmatch(r"(\d+)\s*\^(?:\{\\circ\}|\\circ)", key.strip())
            assert number is not None and key_number
            assert (number == int(key_number[1])) == (after == "equivalent")
            if i in question_angles:
                item["box_answers_question"] = number == question_angles[i]
        rows.append(item)
    return dict(revision=manifest["revision"], shard_sha256=manifest["shards"][0]["sha256"], screened=2048,
                selected_questions=len(set(i for i, _ in locators)), previous_native_sha256=old["native_sha256"],
                current_native_sha256=new["native_sha256"], previous=Counter(old["statuses"]),
                current=Counter(new["statuses"]), results=rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous-python", type=Path, required=True)
    parser.add_argument("--shard", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    data = json.dumps(corpus()).encode()
    controls = [(f"{n}/4", f"{2*n}/{8}", True) for n in range(1, 17)]
    controls += [(f"({n}+x)^2", f"x^2+{2*n}x+{n*n+1}", False) for n in range(1, 17)]
    plain = json.dumps(controls).encode()

    def run(exe, engine, payload, rounds):
        return json.loads(subprocess.check_output(
            [exe, HERE/"trig.py", "--worker", engine, "--rounds", str(rounds)], input=payload, timeout=180))

    field = replay(args.shard, args.previous_python)
    runs = {key: run(exe, pkg, data, 5) for key, exe, pkg in (
        ("previous", args.previous_python, "verimath"), ("development", sys.executable, "verimath"),
        ("math-verify", sys.executable, "math-verify"))}
    control_runs = {key: run(exe, "verimath", plain, 25)
                    for key, exe in (("previous", args.previous_python), ("development", sys.executable))}
    assert runs["development"]["outcomes"] == {"correct": len(corpus())}
    assert all(v["outcomes"] == {"correct": len(controls)} for v in control_runs.values())
    report = dict(pairs=len(corpus()), rounds=5, corpus_sha256=sha256(data).hexdigest(), runs=runs,
                  unmarked=dict(pairs=len(controls), rounds=25, corpus_sha256=sha256(plain).hexdigest(), runs=control_runs),
                  development_sample=field, python=platform.python_version(), platform=platform.platform(),
                  cpu=platform.processor(), dependencies={n: version(n) for n in ("sympy", "lark", "psutil",
                      "latex2sympy2-extended", "pyarrow")})
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print({k: v["outcomes"] for k, v in runs.items()}, field["previous"], field["current"])


if __name__ == "__main__":
    main()
