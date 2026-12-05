"""Evaluate pinned OlympiadBench solutions and all instances of a Khan Academy exercise."""
import argparse
from collections import Counter, defaultdict
from fractions import Fraction
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import re
import subprocess
import sys

import pyarrow.parquet as pq
from verimath import Verifier, _native
from math500 import rational

OLYMPIAD = "7c17ca2662b3ea77cddcb66a64b04ad9b53d3d32fa372d444a4884739eb1638d"
KHAN = "e925279f641e524653230fa8756018fc471b3eeddc87ca1773640d8cffcb6aba"


def olympiadbench(path):
    assert hashlib.sha256(path.read_bytes()).hexdigest() == OLYMPIAD
    counts, skip, controls = defaultdict(Counter), Counter(), defaultdict(Counter)
    diagnostics = Counter()
    graders = {}
    key_graders = {}
    key_statuses = Counter()
    radical_controls = {}
    strict = Verifier()
    fingerprints = []
    fields = ["id", "final_answer", "solution", "is_multiple_answer", "answer_type", "unit", "error"]
    for row in pq.read_table(path, columns=fields).to_pylist():
        if row["is_multiple_answer"] or len(row["final_answer"]) != 1:
            skip["multipart"] += 1
            continue
        if row["unit"] or row["error"]:
            skip["requires unit or error rubric"] += 1
            continue
        kind = row["answer_type"]
        domain = {"Numerical": "auto", "Expression": "auto", "Tuple": "tuple", "Interval": "interval"}[kind]
        if domain not in graders:
            graders[domain] = Verifier(completion=True, answer_type=domain, workers=1)
            key_graders[domain] = Verifier(answer_type=domain, workers=1)
        key = row["final_answer"][0]
        key_statuses[key_graders[domain].verify(key, key).status] += 1
        # From the two external keys with a braced coefficient before a radical:
        # 2*sqrt(53) = sqrt(212), and 5*sqrt(17) = sqrt(425).
        alternative = {2640: "sqrt(212)/7", 3081: "pi*sqrt(425)/4"}.get(row["id"])
        if alternative:
            radical_controls[row["id"]] = [strict.verify(key, answer).status for answer in
                                           (alternative, f"({alternative}) + 1/101")]
        verdict = graders[domain].verify(key, "\n".join(row["solution"]))
        counts[kind][verdict.status] += 1
        if verdict.equivalent is None:
            diagnostics[f"{verdict.side or 'both'} | {verdict.message}"] += 1
        fingerprints.append([row["id"], verdict.status])
        key_text = key.strip()
        if len(key_text) > 2 and key_text[0] == key_text[-1] == "$" and key_text.count("$") == 2:
            key_text = key_text[1:-1].strip()
        value = rational(key_text) if kind == "Numerical" else None
        if value is not None:
            for label, answer in [("equal", value), ("different", value + Fraction(1, value.denominator))]:
                controls[label][strict.verify(key, str(answer)).status] += 1
    assert len({r[0] for r in fingerprints}) == len(fingerprints)
    assert len(fingerprints) + skip.total() == 674
    return dict(graded=len(fingerprints), excluded=skip, worked_solutions=counts, key_self_comparisons=key_statuses,
                abstentions=diagnostics, rational_controls=controls, fractional_root_controls=radical_controls,
                verdicts_sha256=hashlib.sha256(json.dumps(fingerprints).encode()).hexdigest())


def khan(path):
    raw = path.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == KHAN
    html = raw.decode()
    ranges = {name: range(int(lo), int(hi) + 1) for name, lo, hi in
              re.findall(r'<var id="([AD])">randRange\((\d+), (\d+)\)</var>', html)}
    templates = re.findall(r'<div id="([^"]+)">\s*<p class="question">.*?</p>\s*'
                           r'<div><code>(.*?)</code></div>\s*<div class="solution"[^>]*>.*?'
                           r'<span class="sol"><var>(.*?)</var></span>', html, re.S)
    assert len(templates) == 4 and set(ranges) == {"A", "D"}
    grader = Verifier()
    report = {}
    for name, prompt, rule in templates:
        assert rule in ("D * A", "D / A")
        stats = Counter()
        for a in ranges["A"]:
            for d in ranges["D"]:
                variables = {"A": str(a), "D": str(d), "X": "x"}
                equation = re.sub(r"<var>([ADX])</var>", lambda m: variables[m[1]], prompt)
                value = Fraction(d, a) if rule == "D / A" else Fraction(d * a)
                for correct, candidate in [(True, value), (False, value + 1)]:
                    verdict, witness = grader.inspect(equation, f"x={candidate}")
                    stats[verdict.status] += 1
                    assert verdict.equivalent is correct, (name, a, d, candidate)
                    if correct:
                        assert witness is None
                    else:
                        x = Fraction(witness.value)
                        original = a * x == d if rule == "D / A" else x / a == d
                        submitted = x == candidate
                        assert original != submitted and (original, submitted) == (witness.in_expected, witness.in_actual)
                        stats["verified_witnesses"] += 1
        report[name] = stats
    return report


def evaluate(olympiad, exercise):
    return dict(verimath=version("verimath"), native_sha256=hashlib.sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                olympiadbench=olympiadbench(olympiad), khan=khan(exercise))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--worker"]:
        print(json.dumps(evaluate(Path(sys.argv[2]), Path(sys.argv[3]))))
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("olympiad", type=Path)
        parser.add_argument("exercise", type=Path)
        parser.add_argument("--baseline-python", type=Path, required=True)
        parser.add_argument("--output", type=Path, required=True)
        args = parser.parse_args()
        report = dict(olympiadbench_revision="91184b52131e7fc9455fef848035173aea8cc01a", olympiadbench_sha256=OLYMPIAD,
                      khan_revision="9cd98eefcc8907de15f0c01fdd9bbd6750620763", khan_sha256=KHAN,
                      published=json.loads(subprocess.check_output([args.baseline_python, __file__, "--worker", args.olympiad, args.exercise])),
                      candidate=evaluate(args.olympiad, args.exercise))
        assert report["published"]["verimath"] == "0.1.1"
        args.output.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
