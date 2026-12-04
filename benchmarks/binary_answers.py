"""Independently audit explicit yes/no and true/false answers on the development partition."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

from development_delta import compare_development
from openr1_compare import HERE
from radicals import final_box
from verimath import Verifier


OPPOSITE = {"yes": "no", "no": "yes", "true": "false", "false": "true"}


def literal(text):
    text = text.strip().removesuffix(".").strip()
    m = re.fullmatch(r"\\text\{\s*([A-Za-z]+)\s*\}|([A-Za-z]+)", text)
    if not m:
        raise ValueError(f"expected one binary word in {text!r}")
    word = m[1] or m[2]
    if word.lower() not in OPPOSITE or word not in (word.lower(), word.capitalize()):
        raise ValueError("unexpected literal")
    return word.lower()


def submitted(text):
    box = final_box(text)
    if box is not None:
        return literal(box)
    visible = text.strip()
    if visible.startswith("<think>"):
        visible = visible.split("</think>", 1)[1].strip()
    line = visible.splitlines()[-1].strip()
    bold = re.fullmatch(r"\*\*(?:Final answer|Answer)(?::\*\*|\*\*:)\s*\\boxed\{(.+)\}\.?", line, flags=re.I)
    if bold and visible.count(r"\boxed{") == 1:
        return literal(bold[1])
    line = re.sub(r"(?i)^(?:final answer:|the answer is)\s*", "", line)
    return literal(line)


def audit(entry):
    key, answer = literal(entry["expected"]), submitted(entry["actual"])
    if answer not in (key, OPPOSITE[key]) or (key == answer) != (entry["after"] == "equivalent"):
        raise ValueError("independent answer disagreed")
    grader = Verifier(completion=True)
    mixed = "true" if answer in ("yes", "no") else "yes"
    thought, marker, visible = entry["actual"].partition("</think>")
    start = thought + marker if marker else ""
    if (grader.verify(answer, entry["actual"]).equivalent is not True
            or grader.verify(OPPOSITE[answer], entry["actual"]).equivalent is not False
            or grader.verify(mixed, entry["actual"]).equivalent is not None
            or grader.verify(key, start + "\nFinal answer: " + OPPOSITE[answer] + ".\n" + (visible if marker else entry["actual"])).equivalent is not None):
        raise ValueError("positive, negative, mixed-family or conflicting declaration control failed")


def timings(previous):
    rows = [(a, fmt.format(b), a == b)
            for a in OPPOSITE for b in (a, OPPOSITE[a]) for fmt in ("{}", r"\text{{{}}}")]
    controls = [(str(n), f"{2*n}/2", True) for n in range(1, 17)]
    def run(exe, engine, cases):
        return json.loads(subprocess.check_output([exe, HERE / "trig.py", "--worker", engine, "--rounds", "5"],
                          input=json.dumps(cases).encode(), timeout=180))
    focused = {name: run(exe, engine, rows) for name, exe, engine in (
        ("previous", previous, "verimath"), ("development", sys.executable, "verimath"),
        ("math-verify", sys.executable, "math-verify"))}
    unchanged = {name: run(exe, "verimath", controls) for name, exe in (
        ("previous", previous), ("development", sys.executable))}
    assert focused["development"]["outcomes"] == {"correct": len(rows)}
    assert all(r["outcomes"] == {"correct": len(controls)} for r in unchanged.values())
    return dict(rows=len(rows), equal=len(rows)//2, rounds=5, binary_answers=focused, arithmetic_controls=unchanged)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    p.add_argument("--previous-python", type=Path, required=True)
    p.add_argument("--review", type=Path)
    p.add_argument("--timing", action="store_true")
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    if args.timing:
        args.output.write_text(json.dumps(timings(args.previous_python), indent=2) + "\n", encoding="utf-8")
    elif args.review:
        compare_development(args.directory, args.previous_python, args.review, args.output, audit)
    else:
        p.error("provide --review for the development comparison")


if __name__ == "__main__":
    main()
