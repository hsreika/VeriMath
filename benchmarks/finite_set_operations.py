"""Compare exact finite-set operations and replay reviewed OpenR1 set questions."""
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

from trig import worker


def tex_set(values):
    return r"\{" + ",".join(map(str, sorted(values))) + r"\}" if values else r"\emptyset"


def workloads():
    rng = random.Random(2343)
    groups = {"operations": [], "finite_filters": []}
    for _ in range(4):
        a, b = (set(rng.sample(range(-6, 7), 5)) for _ in range(2))
        left, right = tex_set(a), tex_set(b)
        for name, expr, truth in [
            ("operations", left+r"\cup"+right, a | b),
            ("operations", left+r"\cap"+right, a & b),
            ("operations", left+r"\setminus"+right, a - b),
            ("finite_filters", rf"\{{x\in{left}\mid x^2\leq 9\}}", {i for i in a if i*i <= 9}),
        ]:
            for equal in (True, False):
                key = truth if equal else truth | {99}
                groups[name].append((tex_set(key), expr, equal))
    for rows in groups.values():
        rng.shuffle(rows)
    return groups


def grader(engine):
    if engine == "verimath":
        from verimath import Verifier
        v = Verifier(answer_type="set", workers=1, cache_size=0)
        return lambda a, b: v.verify(a, b).equivalent
    if engine == "sympy":
        from latex2sympy2_extended import latex2sympy
        from sympy import FiniteSet, S
        def compare(a, b):
            left, right = (latex2sympy(s).doit() for s in (a, b))
            if all(v is S.EmptySet or isinstance(v, FiniteSet) and not v.free_symbols for v in (left, right)):
                # The TeX package subclasses FiniteSet. Compare native SymPy sets.
                return FiniteSet(*left) == FiniteSet(*right)
            return None
        return compare
    return None  # Use the existing Math-Verify TeX adapter.


def completion_results(rows):
    from verimath import Verifier, _native
    v = Verifier(answer_type="set", completion=True)
    return dict(native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                decisions=[[v.verify(key, response).status, v.verify(expression, response).status]
                           for key, expression, response in rows])


def reviewed_questions():
    from sympy import FiniteSet as F, Interval, S, Symbol, solve_univariate_inequality, solveset
    x = Symbol("x", real=True)
    roots = lambda poly: solveset(poly, x, domain=S.Reals)
    positive_ratio = solve_univariate_inequality(x/(x-2) < 0, x, relational=False)
    return {
        484: (r"\{x\in\{-2,-1,1,2\}\mid x^2-3x+2=0\}", roots(x*x-3*x+2) & F(-2, -1, 1, 2)),
        1783: (r"\{2,5,6\}\cup\{3,5\}", F(2, 5, 6) | F(3, 5)),
        2343: (r"\{1,2,5\}\cap\{1,3,5\}", F(1, 2, 5) & F(1, 3, 5)),
        2514: (r"\{x\in\{0,1,2\}\mid 0<x<2\}", positive_ratio & S.Integers),
        3125: (r"(\{0,1,2,3,4\}\setminus\{0,1\})\cap\{2,3\}", (F(0, 1, 2, 3, 4) - F(0, 1)) & F(2, 3)),
        3157: (r"\{x\in\{-1,2\}\mid -1<x\leq 2\}", roots(x*x-x-2) & Interval.Lopen(-1, 2)),
    }


def replay(shard, baseline_python):
    from complex_numbers import final_box
    from openr1_full import source
    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    if digest != manifest["shards"][0]["sha256"]:
        raise ValueError("expected the pinned first development shard")

    integer_set = re.compile(r"\s*\\\{\s*(-?\d+(?:\s*,\s*-?\d+)*)\s*\\\}\s*")
    questions = reviewed_questions()
    ids, rows = [], []
    for i, row in enumerate(islice(source(shard, ["problem", "answer", "generations"]), 4096)):
        if (not re.search(r"\\(?:cup|cap|complement)\b|[∪∩]", row["problem"])
                or not (key := integer_set.fullmatch(row["answer"]))):
            continue
        expression, solution = questions[i]
        if set(map(int, key[1].split(","))) != set(solution):
            raise ValueError(f"reference and independent solution differ at {i}")
        for j, response in enumerate(row["generations"]):
            boxed = integer_set.fullmatch(final_box(response))
            if boxed is None or set(map(int, boxed[1].split(","))) != set(solution):
                raise ValueError(f"independent box audit failed at {i}/{j}")
            ids.append((i, j))
            rows.append((row["answer"], expression, response))
    if set(i for i, _ in ids) != questions.keys() or len(rows) != 12:
        raise ValueError("development selection changed")
    baseline = json.loads(subprocess.check_output([baseline_python, __file__, "--completions"],
                                                  input=json.dumps(rows).encode(), timeout=120))
    dev = completion_results(rows)
    results = [dict(row=i, generation=j, stable_original=so, stable_rewritten=sr,
                    development_original=do, development_rewritten=dr, agrees_with_prompt=True)
               for (i, j), (so, sr), (do, dr) in zip(ids, baseline["decisions"], dev["decisions"], strict=True)]
    for row in results:
        if row["development_original"] != row["development_rewritten"]:
            raise ValueError("equivalent reference forms produced different development grades")
        if row["stable_original"] == "equivalent" and row["development_original"] != "equivalent":
            raise ValueError("lost a verified correct baseline decision")
        if "not_equivalent" in (row["stable_original"], row["stable_rewritten"], row["development_original"]):
            raise ValueError("a decided grade contradicts the independent prompt solution")
    return dict(revision=manifest["revision"], shard_sha256=digest, screened=4096, selected=len(questions),
                responses=len(rows), stable_native_sha256=baseline["native_sha256"], results=results,
                counts={k: Counter(r[k] for r in results) for k in
                        ("stable_original", "development_original", "stable_rewritten", "development_rewritten")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--baseline-python", type=Path)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--worker", choices=("verimath", "math-verify", "sympy"))
    parser.add_argument("--completions", action="store_true")
    args = parser.parse_args()
    if args.completions:
        print(json.dumps(completion_results(json.load(sys.stdin))))
        return
    if args.worker:
        grade = grader(args.worker)
        print(json.dumps({name: worker(args.worker, rows, args.rounds, grade)
                          for name, rows in json.load(sys.stdin).items()}))
        return
    if not args.output or not args.baseline_python or args.rounds < 1:
        parser.error("provide the stable interpreter, an output path and a positive round count")

    from verimath import _native
    corpus = workloads()
    data = json.dumps(corpus).encode()
    report = dict(cases={name: len(rows) for name, rows in corpus.items()}, rounds=args.rounds,
                  corpus_sha256=sha256(data).hexdigest(), native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  platform=platform.platform(), python=platform.python_version(), cpu=platform.processor(),
                  dependencies={p: version(p) for p in ("latex2sympy2-extended", "sympy", "psutil")}, runs={})
    for name, package in [("stable", "verimath"), ("development", "verimath"), ("math-verify", "math-verify"), ("sympy", "sympy")]:
        python = args.baseline_python if name == "stable" else sys.executable
        output = subprocess.check_output([python, __file__, "--worker", package, "--rounds", str(args.rounds)],
                                         input=data, timeout=240)
        report["runs"][name] = json.loads(output)
    for name, rows in corpus.items():
        if report["runs"]["development"][name]["outcomes"] != {"correct": len(rows)}:
            raise ValueError(report["runs"]["development"][name])
    # Check the common TeX input before attempting a timed MathHook comparison.
    from mathhook import parse as mathhook_parse
    probe = r"\{1,2\}\cap\{2,3\}"
    try:
        parsed = str(mathhook_parse(probe))
    except ValueError as exc:
        parsed = type(exc).__name__
    report["mathhook_parse_probe"] = dict(version=version("mathhook"), input=probe, result=parsed)
    if args.shard:
        report["development_sample"] = replay(args.shard, args.baseline_python)
    args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
