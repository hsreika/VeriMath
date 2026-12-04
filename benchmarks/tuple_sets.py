"""Benchmark complete sets of ordered tuples and replay a fixed development sample."""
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

from periodic import dataset_verdicts

HERE = Path(__file__).resolve().parent
SELECTED = {18, 265, 459, 490, 674, 679, 837, 870, 1002}
EXCLUDED = {73, 211, 443, 461, 562, 774, 902, 972, 1011}


def render(points):
    return r"\left\{" + ",".join(f"({x},{y})" for x, y in points) + r"\right\}"


def corpus():
    rows = []
    for i in range(-4, 4):
        a, b = (i, i + 3), (i + 1, i + 4)
        for other in [[b, a], [a, a, b], [b], [a[::-1], b]]:
            rows.append((render([a, b]), render(other), {a, b} == set(other)))
    random.Random(1803).shuffle(rows)
    return rows


def solutions(row):
    # Independent reductions from the original questions are in tuple-sets.md.
    if row == 18:
        return {(a, b, c) for a in range(1, 11) for b in range(1, 11) for c in range(1, 11)
                if 2 * (a*a - b*b) == c*c}
    if row == 265:
        return {(d - 3, d + 3//d) for d in [-3, -1, 1, 3]}
    if row == 459:
        return {((d + 7//d)//2, (7//d - d)//2) for d in [-7, -1, 1, 7]}
    import sympy as sp
    x, e = sp.symbols("x e", real=True)
    if row == 679:
        poly = x*x - 4*x + e
        composition = sp.Poly(poly.subs(x, poly), x)
        return {tuple(int(composition.nth(k).subs(e, root)) for k in (2, 1))
                for root in sp.real_roots(composition.nth(0) - 40)}
    if row == 870:
        return {(int(t), int(s-t), int(12-s))
                for s in sp.real_roots(e*e + 30 + (12-e)**2 - 230)
                for t in sp.real_roots(x*x - s*x - 15)}
    raise ValueError(f"source row {row} requires new independent adjudication")


def read_integer_tuples(text, *, boxed):
    pattern = r"\(\s*(-?\d+(?:\s*,\s*-?\d+)+)\s*\)"
    if boxed:
        text = text.rsplit("</think>", 1)[-1]
        pattern = r"\\boxed\{\s*" + pattern + r"\s*\}"
    entries = re.findall(pattern, text)
    if not entries or (boxed and len(entries) != text.count(r"\boxed{")):
        raise ValueError("expected one complete integer tuple per visible box")
    if not boxed and re.sub(pattern, "", text).replace(",", "").strip():
        raise ValueError("unexpected material outside reference tuples")
    return {tuple(int(n) for n in entry.split(",")) for entry in entries}


def replay(shard, previous_python):
    from openr1_full import source

    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    if digest != manifest["shards"][0]["sha256"]:
        raise ValueError("expected the pinned first development shard")
    ids, pairs, candidates = [], [], set()
    for i, row in enumerate(islice(source(shard, ["answer", "generations"]), 1024)):
        if len(re.findall(r"\([^()]*[,;][^()]*\)", row["answer"])) < 2:
            continue
        candidates.add(i)
        if i in SELECTED:
            for g, text in enumerate(row["generations"]):
                ids.append((i, g))
                pairs.append((row["answer"], text))
    if candidates != SELECTED | EXCLUDED:
        raise ValueError("source screen changed")
    previous = json.loads(subprocess.check_output(
        [previous_python, HERE / "periodic.py", "--previous-worker"],
        input=json.dumps(pairs).encode(), timeout=60))
    current = dataset_verdicts(pairs, "tuple_set")
    results = []
    for (i, g), (key, text), old, new in zip(ids, pairs, previous["statuses"], current["statuses"], strict=True):
        entry = dict(row=i, generation=g, default_before=old, tuple_set=new)
        if new in ("equivalent", "not_equivalent"):
            oracle = solutions(i)
            if read_integer_tuples(key, boxed=False) != oracle:
                raise ValueError(f"reference differs from question at {i}")
            correct = read_integer_tuples(text, boxed=True) == oracle
            if correct != (new == "equivalent"):
                raise ValueError(f"source disagreement at {i}/{g}")
            entry["submission_solves_question"] = correct
        results.append(entry)
    return dict(revision=manifest["revision"], shard_sha256=digest, screened_keys=1024,
                candidates=sorted(candidates), selected_questions=sorted(SELECTED),
                previous_native_sha256=previous["native_sha256"], previous_default=Counter(previous["statuses"]),
                tuple_set=Counter(current["statuses"]), results=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--previous-python", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--worker", choices=("verimath", "math-verify"))
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.worker:
        from trig import worker
        compare = None
        if args.worker == "verimath":
            from verimath import Verifier
            grade = Verifier(answer_type="tuple_set", workers=1, cache_size=0)
            compare = lambda a, b: grade.verify(a, b).equivalent
        print(json.dumps(worker(args.worker, json.load(sys.stdin), args.rounds, compare)))
        return
    if not args.output or bool(args.shard) != bool(args.previous_python):
        parser.error("supply --output and give both --shard and --previous-python for the replay")
    from verimath import _native
    rows = corpus()
    data = json.dumps(rows).encode()
    report = dict(pairs=len(rows), equivalent=sum(t for _, _, t in rows), rounds=args.rounds,
                  inputs_sha256=sha256(data).hexdigest(), python=platform.python_version(),
                  platform=platform.platform(), cpu=platform.processor(),
                  native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  dependencies={p: version(p) for p in ("psutil", "sympy", "latex2sympy2-extended")}, runs={})
    for engine in ("verimath", "math-verify"):
        report["runs"][engine] = json.loads(subprocess.check_output(
            [sys.executable, __file__, "--worker", engine, "--rounds", str(args.rounds)], input=data, timeout=180))
    if report["runs"]["verimath"]["outcomes"] != {"correct": len(rows)}:
        raise ValueError(report["runs"]["verimath"]["outcomes"])
    if args.shard:
        report["development_sample"] = replay(args.shard, args.previous_python)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
