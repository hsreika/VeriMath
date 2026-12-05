"""Time exact principal-angle comparisons and replay a filtered development sample."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
import random
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent


def corpus():
    rows = []
    for a, b, h in ((3, 4, 5), (5, 12, 13), (7, 24, 25), (8, 15, 17)):
        assert a*a + b*b == h*h
        sin = rf"\arcsin\left(\frac{{{a}}}{{{h}}}\right)"
        cos = rf"\arccos\left(\frac{{{b}}}{{{h}}}\right)"
        tan = rf"\arctan\left(\frac{{{a}}}{{{b}}}\right)"
        # The same acute angle, its negative, its supplement, and a full revolution.
        rows.extend([(sin, cos, True), (cos, tan, True), (sin, "-"+tan, False),
                     (cos, r"\pi-"+sin, False), (tan, r"2\pi+"+sin, False),
                     (r"\frac{\pi}{2}-"+sin,
                      rf"\arctan\left(\frac{{{b}}}{{{a}}}\right)", True)])
    random.Random(108).shuffle(rows)
    return rows


def question_oracles():
    import sympy as sp
    # Row 1395: B=(3,0), D=(0,4), M=B+t(D−B) is on the circle with diameter AB.
    t = Fraction(9, 25)
    mx, my = 3*(1-t), 4*t
    assert mx*mx + my*my == 3*mx
    am, ac = my/mx, Fraction(1, 3)
    tangent = (am-ac)/(1+am*ac)
    # Row 3769: direction vectors after multiplying by 3 in a regular
    # tetrahedron with vertices (1,1,1), (1,-1,-1), (-1,1,-1), (-1,-1,1).
    mn, pq = sp.Matrix([-1,-1,-4]), sp.Matrix([4,1,-1])
    return {1395: sp.atan(sp.Rational(tangent)),
            3769: sp.acos(abs(mn.dot(pq))/(mn.norm()*pq.norm()))}


def replay(shard, previous_python):
    import sympy as sp
    from sympy.parsing.latex import parse_latex
    from complex_numbers import final_box
    from logarithms import grade_completions
    from openr1_full import source

    manifest = json.loads((HERE/"openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    if digest != manifest["shards"][0]["sha256"]:
        raise ValueError("expected the pinned first development shard")
    ids, pairs = [], []
    for index, row in enumerate(islice(source(shard, ["answer", "generations"]), 4096)):
        if re.search(r"arc(?:sin|cos|tan)", row["answer"]):
            for generation, answer in enumerate(row["generations"]):
                ids.append((index, generation))
                pairs.append((row["answer"], answer))
    previous = json.loads(subprocess.check_output(
        [previous_python, HERE/"logarithms.py", "--grade-completions"], input=json.dumps(pairs).encode()))
    current = grade_completions(pairs)
    oracle = question_oracles()
    results = []
    for (row, generation), (_, text), old, new in zip(ids, pairs, previous["statuses"], current["statuses"], strict=True):
        item = dict(row=row, generation=generation, before=old, after=new)
        if new in ("equivalent", "not_equivalent") and row in oracle:
            submitted = parse_latex(final_box(text), backend="lark")
            difference = sp.simplify(submitted - oracle[row])
            if difference.is_zero is None or difference.is_zero != (new == "equivalent"):
                raise ValueError(f"source-question check disagreed for {row}/{generation}")
            item["agrees_with_question"] = bool(difference.is_zero)
        results.append(item)
    return dict(revision=manifest["revision"], shard_sha256=digest, screened_questions=4096,
                selected_questions=len(set(i for i, _ in ids)), previous=Counter(previous["statuses"]),
                development=Counter(current["statuses"]), results=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous-python", required=True, type=Path)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    from verimath import _native
    data = json.dumps(corpus()).encode()
    previous_hash = subprocess.check_output([
        args.previous_python, "-c", "from hashlib import sha256;from pathlib import Path;from verimath import _native;"
        "print(sha256(Path(_native.__file__).read_bytes()).hexdigest())"], text=True).strip()
    report = dict(pairs=len(corpus()), rounds=args.rounds, corpus_sha256=sha256(data).hexdigest(),
                  previous_native_sha256=previous_hash, native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  platform=platform.platform(), cpu=platform.processor(), python=platform.python_version(),
                  dependencies={p: version(p) for p in ("psutil", "sympy", "lark", "latex2sympy2-extended")}, runs={})
    for name, package in [("previous", "verimath"), ("development", "verimath"),
                          ("math-verify", "math-verify"), ("sympy", "sympy")]:
        exe = args.previous_python if name == "previous" else sys.executable
        raw = subprocess.check_output([exe, HERE/"trig.py", "--worker", package,
                                       "--rounds", str(args.rounds)], input=data, timeout=240)
        report["runs"][name] = json.loads(raw)
    if report["runs"]["development"]["outcomes"] != {"correct": len(corpus())}:
        raise ValueError(report["runs"]["development"])
    if args.shard:
        report["development_sample"] = replay(args.shard, args.previous_python)
    args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
