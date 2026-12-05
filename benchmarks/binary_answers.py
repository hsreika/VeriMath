"""Independently audit explicit yes/no and true/false answers on the development partition."""
import re

from development_delta import run_comparison, time_comparisons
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
    focused, unchanged = time_comparisons(previous, rows, controls)
    return dict(rows=len(rows), equal=len(rows)//2, rounds=5, binary_answers=focused, arithmetic_controls=unchanged)


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
