"""Measure the combined labelled quadratic cases on the frozen milestone engines."""
import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
import random
import subprocess
import sys

from algebra_milestone_review import classify
from fourth_roots import invoke
from openr1_compare import digest
from quadratic_boundaries import corpus as irrational_boundaries
from quadratic_relations import corpus as rational_boundaries
from verimath import _native


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    cases = rational_boundaries() + irrational_boundaries()
    random.Random(1729).shuffle(cases)
    assert len(cases) == len(set(cases)) == 116
    checked = Counter(classify(a, r"\boxed{" + b + "}", "equivalent" if truth else "not_equivalent")
                      for a, b, truth in cases)
    assert checked == {"equivalent": 58, "not_equivalent": 58}
    runs = {label: invoke(python, engine, cases) for label, python, engine in [
        ("previous", args.previous_python, "verimath"),
        ("candidate", sys.executable, "verimath"),
        ("math-verify", sys.executable, "math-verify"),
    ]}
    assert runs["candidate"]["outcomes"] == {"correct": len(cases)}
    previous_digest = subprocess.check_output([args.previous_python, "-c",
        "from pathlib import Path; from hashlib import sha256; from verimath import _native;"
        "print(sha256(Path(_native.__file__).read_bytes()).hexdigest())"], text=True).strip()
    report = dict(pairs=len(cases), expected=checked, runs=runs, timed_sweeps=3,
                  corpus_sha256=sha256(json.dumps(cases).encode()).hexdigest(),
                  previous_native_sha256=previous_digest, candidate_native_sha256=digest(_native.__file__),
                  python=platform.python_version(), platform=platform.platform(), cpu=platform.processor(),
                  dependencies={p: version(p) for p in ("sympy", "latex2sympy2-extended", "psutil", "lark")})
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print({k: v["outcomes"] for k, v in runs.items()})


if __name__ == "__main__":
    main()
