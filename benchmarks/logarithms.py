"""Small exact-logarithm comparison and a pinned OpenR1 development replay."""
import argparse
from collections import Counter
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


def corpus():
    # Group each call so the common TeX corpus gives every parser the same scope.
    def ln(arg):
        return rf"(\ln({arg}))"

    def based(base, arg):
        return rf"(\log_{{{base}}}({arg}))"

    rows = []
    for a, b in [(2, 3), (3, 5), (5, 7), (7, 11)]:
        # Equalities follow from the real product, quotient and change-of-base
        # rules. Adding a nonzero rational to one side gives the negative label.
        for key, submission in [
            (ln(a*b), f"{ln(a)}+{ln(b)}"),
            (ln(rf"\frac{{{a}}}{{{b}}}"), f"{ln(a)}-{ln(b)}"),
            (based(a, b), rf"\frac{{{ln(b)}}}{{{ln(a)}}}"),
            (based(a, a**3), "3"),
        ]:
            rows.extend([(key, submission, True), (key, submission+r"+\frac{1}{101}", False)])
    random.Random(407).shuffle(rows)
    return rows


def prompt_answers():
    import sympy as s
    t = s.Symbol("t", positive=True)
    return {
        247: s.log(3)/s.log(2),  # Positive root of t²−t−6, t=2^x.
        407: s.integrate(t*(4*t-1)/(3*(4*t+1)), (t, 0, 1)),
        730: s.log(s.Rational(5, 2)) - s.log(s.E/2),
        1046: s.integrate((t**2+1)/(t**2-1), (t, 3, 4)),
        2073: s.log(s.tan(s.pi/4)) - s.log(s.tan(s.pi/6)),
        3110: s.integrate(t*(t+1)/(2*(t-1)), (t, 2, 3)),
        3368: -2/(-s.log(2)),
    }


def grade_completions(pairs):
    from verimath import Verifier, _native
    grade = Verifier(completion=True)
    return dict(statuses=[grade.verify(key, answer).status for key, answer in pairs],
                native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest())


def replay(shard, baseline_python):
    import sympy as sp
    from sympy.parsing.latex import parse_latex
    from complex_numbers import final_box
    from openr1_full import source

    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    if digest != manifest["shards"][0]["sha256"]:
        raise ValueError("expected pinned development shard zero")
    ids, pairs = [], []
    for index, row in enumerate(islice(source(shard, ["answer", "generations"]), 4096)):
        if re.search(r"\\ln|\\log|\\exp", row["answer"]):
            for generation, response in enumerate(row["generations"]):
                ids.append((index, generation))
                pairs.append((row["answer"], response))
    baseline = json.loads(subprocess.check_output([baseline_python, __file__, "--grade-completions"],
                                                  input=json.dumps(pairs).encode(), timeout=90))
    candidate = grade_completions(pairs)
    def read(expr):
        # Spell out the usual scope of an ungrouped numeric atom before a sum.
        # Lark otherwise returns both ln(5)-1 and ln(5-1) for the same input.
        text = expr.replace(r"\dfrac", r"\frac").replace(r"\tfrac", r"\frac")
        text = re.sub(r"\\ln\s*([0-9]+)(?=\s*[+-])", r"(\\ln(\1))", text)
        return parse_latex(text, backend="lark")

    solutions, results = prompt_answers(), []
    for (index, generation), (key, response), old, new in zip(
        ids, pairs, baseline["statuses"], candidate["statuses"], strict=True
    ):
        result = dict(row=index, generation=generation, stable=old, development=new)
        if new in ("equivalent", "not_equivalent"):
            solution = solutions[index]
            key_valid = sp.simplify(read(key)-solution) == 0
            difference = sp.simplify(read(final_box(response))-solution)
            if not key_valid or difference.is_zero is None or difference.is_zero != (new == "equivalent"):
                raise ValueError(f"prompt audit failed at {index}/{generation}")
            result["agrees_with_prompt"] = difference.is_zero
        results.append(result)
    return dict(revision=manifest["revision"], shard_sha256=digest, screened_questions=4096,
                selected_questions=len(set(i for i, _ in ids)), responses=len(pairs),
                stable_native_sha256=baseline["native_sha256"], stable=Counter(baseline["statuses"]),
                development=Counter(candidate["statuses"]), results=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-python", type=Path)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--grade-completions", action="store_true")
    args = parser.parse_args()
    if args.grade_completions:
        print(json.dumps(grade_completions(json.load(sys.stdin))))
        return
    if not args.baseline_python or not args.output or args.rounds < 1:
        parser.error("provide a stable interpreter, an output path and at least one timed round")
    from verimath import _native
    rows = corpus()
    data = json.dumps(rows).encode()
    report = dict(rows=len(rows), equal=sum(truth for _, _, truth in rows), rounds=args.rounds,
                  corpus_sha256=sha256(data).hexdigest(), native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  platform=platform.platform(), cpu=platform.processor(), python=platform.python_version(),
                  dependencies={p: version(p) for p in ("sympy", "lark", "latex2sympy2-extended", "psutil")}, runs={})
    for name, package in [("stable", "verimath"), ("development", "verimath"), ("math-verify", "math-verify"), ("sympy", "sympy")]:
        python = args.baseline_python if name == "stable" else sys.executable
        raw = subprocess.check_output([python, Path(__file__).with_name("trig.py"), "--worker", package,
                                      "--rounds", str(args.rounds)], input=data, timeout=240)
        report["runs"][name] = json.loads(raw)
    if report["runs"]["development"]["outcomes"] != {"correct": len(rows)}:
        raise ValueError(report["runs"]["development"]["outcomes"])
    if args.shard:
        report["development_sample"] = replay(args.shard, args.baseline_python)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
