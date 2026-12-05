"""Measure agreement with worked MATH-500 solutions and separately label rational controls."""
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

from verimath import Verifier, _native

REVISION = "6e4ed1a2a79af7d8630a6b768ec859cb5af4d3be"
SHA256 = "35dc41080a3680858b27fa7e0533d2d547825316fc5dafe5d316f4ccc5a06132"
TEX_FRACTION = re.compile(r"(-?)\\(?:dfrac|frac|tfrac)\{(-?[0-9]+)\}\{([1-9][0-9]*)\}")


def rational(key):
    if re.fullmatch(r"-?[0-9]+(?:\.[0-9]+)?", key):
        return Fraction(key)
    if match := TEX_FRACTION.fullmatch(key):
        result = Fraction(int(match[2]), int(match[3]))
        return -result if match[1] else result
    return None


def evaluate(path):
    data = path.read_bytes()
    assert hashlib.sha256(data).hexdigest() == SHA256
    grade, strict = Verifier(completion=True, workers=1), Verifier(workers=1)
    statuses, controls, reasons = Counter(), defaultdict(Counter), Counter()
    key_statuses = Counter()
    observed = []
    for line in data.splitlines():
        row = json.loads(line)
        key = row["answer"]
        key_statuses[strict.verify(key, key).status] += 1
        verdict = grade.verify(key, row["solution"])
        statuses[verdict.status] += 1
        if verdict.equivalent is None:
            reasons[f"{verdict.side or 'both'} | {verdict.message}"] += 1
        observed.append([row["unique_id"], verdict.status])
        value = rational(key)
        if value is not None:
            # The two candidates differ by one positive unit in the reduced denominator.
            for label, candidate in (("equal", value), ("different", value + Fraction(1, value.denominator))):
                controls[label][strict.verify(key, str(candidate)).status] += 1
    assert statuses.total() == len({r[0] for r in observed}) == 500
    return dict(version=version("verimath"), native_sha256=hashlib.sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                solution_statuses=statuses, solution_verdicts_sha256=hashlib.sha256(json.dumps(observed).encode()).hexdigest(),
                abstentions=reasons, key_self_comparisons=key_statuses, rational_controls=controls)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--worker"]:
        print(json.dumps(evaluate(Path(sys.argv[2]))))
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("input", type=Path)
        parser.add_argument("--baseline-python", type=Path, required=True)
        parser.add_argument("--output", type=Path, required=True)
        args = parser.parse_args()
        report = dict(dataset="HuggingFaceH4/MATH-500", revision=REVISION, file_sha256=SHA256,
                      published=json.loads(subprocess.check_output([args.baseline_python, __file__, "--worker", args.input])),
                      candidate=evaluate(args.input))
        assert report["published"]["version"] == "0.1.1"
        args.output.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
