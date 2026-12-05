"""Replay named set operations and independently check both gained and withdrawn decisions."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import platform
import random
import subprocess
import sys
import re
from pathlib import Path

from openr1_compare import DECISIONS
from development_delta import compare_development
from verimath import Verifier


def task_solution(entry):
    # These are source problems, never data supplied to the production verifier.
    problem = entry["problem"]
    op = re.search(r"([A-Z])\s*(\\(?:cap|cup)|[∩∪])\s*([A-Z])\s*(?:=|\$|[.?])", problem)
    literals = dict(re.findall(r"([A-Z])\s*=\s*\\\{\s*([-0-9,\s]+)\s*\\\}", problem))
    if op and op[1] in literals and op[3] in literals:
        a, b = ({int(x) for x in literals[var].split(",")} for var in (op[1], op[3]))
        if "universal set" in problem:
            if b <= a or entry["after"] in DECISIONS:
                raise ValueError("inconsistent universal-set premise requires review")
        return a | b if op[2] in (r"\cup", "∪") else a & b

    q = entry["question_sha256"][:16]
    # Each comprehension ranges over a complete finite operand or an analytically
    # bounded integer domain. For base 2 the logarithm is strictly increasing.
    if q == "9e10103d29472ee8":
        return {x for x in (0, 1, 2) if x*x-x <= 0}
    if q == "75c011d9341a6a4a":
        return {x for x in (0, 1, 2) if 1 < x+1 < 4}
    if q == "532a53650e022884":
        return {x for x in (1, 2, 3, 4) if 2 <= x <= 3}
    if q == "f89434cc9e17f953":
        return {x for x in (-2, -1, 1, 2) if x*x-3*x+2 == 0}
    if q == "cfecc1a9f25ff7bf":
        return {1j**k for k in range(1, 5)} & {1, -1}
    if q == "f9804365dd5df30b":
        return {x for x in (-2, -1, 1, 2) if x > 0}  # Real domain of ln(x).
    if q == "e1950cd57e1d769c":
        a = {-1, 0, 1}
        return a & {(-1 if x % 2 else 1) for x in a}  # cos(pi*x) on integer x.
    if q == "6a3833239bc269e9":
        return {x for x in range(-2, 3) if 0 <= x <= 4**2}
    if q == "5b041ef5db62cd59":
        return {x for x in (-2, -1, 0, 1, 2) if x % 2 == 0}
    if q == "59ad03a366ef2db9":
        return {x for x in (-1, 0, 1, 2, 3) if x*x-2*x <= 0}
    if q == "834cdfb512a17719":
        a = {1, 2, 3, 4}
        return a & {2*x-1 for x in a}
    if q == "d6031c2d350e1051":
        return {x for x in (0, 2, 4) if 0 < x+1 < 4}
    if q == "9fb50d526d63600c":
        return {x for x in range(1, 7) if -2 < x < 5}
    if q == "73d0b1934ac1db7e":
        return {x for x in (1, 2, 3) if x < 3}
    raise ValueError("source question needs independent review")


def audit(entry):
    from listed_sets import read_set
    from radicals import final_box
    expected = read_set(entry["expected"])
    boxed = final_box(entry["actual"])
    if boxed is None or expected != read_set(boxed) or expected != task_solution(entry):
        raise ValueError("independent set reader or source computation disagrees")
    grade = Verifier(completion=True)
    result = grade.verify(entry["expected"], entry["actual"])
    if entry["before"] in DECISIONS:
        if result.equivalent is not None or result.side != "actual" or result.offset is None:
            raise ValueError("withdrawn result needs a submission-side diagnostic")
        if entry["actual"].encode()[result.offset:].startswith(b"\\boxed{"):
            raise ValueError("expected the earlier claim to cause the withdrawal")
        return
    if result.equivalent is not True:
        raise ValueError("unexpected new decision")
    begin, marker, visible = entry["actual"].partition("</think>")
    if not marker:
        begin, visible = "", begin
    for conflict in ("Suppose this restriction holds.", "Final answer: 0.",
                     r"The intersection \(A \cap B\) is \(\{101,102\}\)."):
        if grade.verify(entry["expected"], begin + marker + "\n" + conflict + "\n" + visible).equivalent is not None:
            raise ValueError("conflicting or conditional submission received a decision")


def cases():
    def display(points):
        return r"\{" + ",".join(map(str, points)) + r"\}"
    rows = []
    for n in range(8):
        a, b = {n, n+1, n+2, n+3}, {n+2, n+3, n+4}
        for name, op, solution in (("intersection", r"\cap", a & b),
                                    ("union", r"\cup", a | b),
                                    ("difference", r"\setminus", a - b)):
            expected = display(sorted(solution))
            wrong = display(sorted(solution | {11+n}))
            intro = rf"The {name} \(A {op} B\) is "
            result = rf"\(\boxed{{{expected}}}\)."
            rows.extend([(expected, intro + result, True),
                         (expected, intro + rf"\(\boxed{{{wrong}}}\).", False),
                         (expected, "Assuming an extra condition.\n" + intro + result, None),
                         (expected, intro + rf"\({wrong}\)." + "\nFinal answer: " + result, None),
                         (expected, intro + rf"\({display(sorted(solution, reverse=True))}\)." +
                          "\nFinal answer: " + result, True)])
    random.Random(1729).shuffle(rows)
    return rows


def worker():
    from trig import worker as time_worker
    rows = json.load(sys.stdin)
    grader = Verifier(completion=True, workers=1, cache_size=0)

    def check(key, answer):
        return grader.verify(key, answer).equivalent

    by_expectation = Counter()
    label = {True: "accept", False: "reject", None: "review"}
    for key, text, truth in rows:
        by_expectation[f"{label[truth]} -> {label[check(key, text)]}"] += 1
    result = time_worker("verimath", rows, 31, check)
    print(json.dumps(dict(by_expectation=by_expectation, **result)))


def timings(previous):
    from development_delta import interleaved_scalar_timings
    from openr1_compare import digest
    from verimath import _native
    rows = cases()
    payload = json.dumps(rows).encode()
    engines = {label: json.loads(subprocess.check_output([exe, __file__, "--worker"], input=payload, timeout=180))
               for label, exe in (("previous", previous), ("development", sys.executable))}
    if engines["development"]["by_expectation"] != {"accept -> accept": 48, "reject -> reject": 24,
                                                   "review -> review": 48}:
        raise ValueError("labelled set controls changed")
    scalar = [(f"(x+{k})^2", f"x^2+{2*k}x+{k*k+int(not equal)}", equal)
              for k in range(1, 17) for equal in (True, False)]
    random.Random(1729).shuffle(scalar)
    # The shorter scalar control is sensitive to scheduler noise. Use longer,
    # matched runs and alternate which build goes first within each pair.
    longer = []
    for index in range(6):
        pair = {}
        sequence = (("previous", previous), ("development", sys.executable))
        for name, exe in (sequence if index % 2 == 0 else reversed(sequence)):
            result = json.loads(subprocess.check_output(
                [exe, Path(__file__).with_name("trig.py"), "--worker", "verimath", "--rounds", "1201"],
                input=json.dumps(scalar).encode(), timeout=120))
            if result["outcomes"] != {"correct": len(scalar)}:
                raise ValueError("scalar control changed")
            pair[name] = result
        longer.append(pair)
    return dict(platform=platform.platform(), python=platform.python_version(),
                native_sha256=digest(_native.__file__), pairs=len(rows), rounds=31,
                workload_sha256=sha256(payload).hexdigest(), engines=engines, long_scalar_pairs=longer,
                **interleaved_scalar_timings(previous, scalar))


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        worker()
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("directory", type=Path)
        parser.add_argument("--previous-python", type=Path, required=True)
        parser.add_argument("--output", type=Path, required=True)
        mode = parser.add_mutually_exclusive_group(required=True)
        mode.add_argument("--review", type=Path)
        mode.add_argument("--timing", action="store_true")
        args = parser.parse_args()
        if args.timing:
            args.output.write_text(json.dumps(timings(args.previous_python), indent=2) + "\n", encoding="utf-8")
        else:
            compare_development(args.directory, args.previous_python, args.review, args.output, audit,
                                audit_withdrawal=audit)
