"""Benchmark finite unions of periodic solution families and audit a small OpenR1 sample."""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import islice
import json
from math import lcm
from pathlib import Path
import platform
import random
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent


def builder(parts):
    return r"\cup".join(rf"\left\{{{a}+({d})k\mid k\in\mathbb{{Z}}\right\}}" for a, d in parts)


def corpus():
    rows = []
    for a, d in [(0, 1), (1, 2), (-4, 3), (7, 4), (-3, 5), (11, 6)]:
        left = [(a, d)]
        for right in [[(a+3*d, -d)], [(a, 2*d), (a+d, 2*d)], [(a, 2*d)], [(a+1, 2*d)]]:
            period = lcm(*(abs(step) for _, step in left+right))
            def values(parts):
                return {x for x in range(period) if any((x-start) % step == 0 for start, step in parts)}
            rows.append((builder(left), builder(right), values(left) == values(right)))
    random.Random(126).shuffle(rows)
    return rows


def dataset_verdicts(rows, rubric):
    from verimath import Verifier, _native
    grade = Verifier(answer_type=rubric, completion=True, cache_size=0, workers=1)
    return dict(native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                statuses=[grade.verify(key, text).status for key, text in rows])


def source_agreement(index, text):
    """Compare the two affine lattices in rational multiples of pi."""
    import sympy as sp
    from sympy.parsing.latex import parse_latex
    from complex_numbers import final_box
    # The three independent equation reductions are given in periodic.md.
    reference = {1618:(sp.Rational(1, 4), 2), 2262:(sp.Rational(1, 4), sp.Rational(1, 2)),
                 7538:(sp.Rational(-1, 4), 1)}
    start, step = reference[index]
    raw = final_box(text).strip().removeprefix("x =").strip()
    value = parse_latex(raw.replace(r"\pi", "z"), backend="lark").subs(sp.Symbol("z"), sp.pi)
    symbol, = value.free_symbols
    polynomial = sp.Poly(sp.expand(value/sp.pi), symbol, domain=sp.QQ)
    assert polynomial.degree() == 1
    slope, offset = polynomial.all_coeffs()
    return bool(abs(slope) == step and ((offset-start)/step).is_integer)


def replay(shard, previous_python):
    from openr1_full import source
    manifest = json.loads((HERE/"openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    if digest != manifest["shards"][0]["sha256"]:
        raise ValueError("expected the pinned first development shard")
    ids, pairs = [], []
    for i, row in enumerate(islice(source(shard, ["answer", "generations"]), 8192)):
        if re.search(r"(?:\\in|∈)\s*(?:\\mathbb\s*\{?Z|\\mathbf\{Z|Z|ℤ)", row["answer"]):
            for g, text in enumerate(row["generations"]):
                ids.append((i, g))
                pairs.append((row["answer"], text))
    previous = json.loads(subprocess.check_output([previous_python, __file__, "--previous-worker"],
                                                   input=json.dumps(pairs).encode()))
    current = dataset_verdicts(pairs, "periodic")
    results = []
    for (row, gen), (_, text), old, new in zip(ids, pairs, previous["statuses"], current["statuses"], strict=True):
        item = dict(row=row, generation=gen, previous_default=old, periodic=new)
        if new in ("equivalent", "not_equivalent"):
            item["matches_source_equation"] = source_agreement(row, text)
            if item["matches_source_equation"] != (new == "equivalent"):
                raise ValueError(f"disagreement with source equation at {row}/{gen}")
        results.append(item)
    return dict(revision=manifest["revision"], shard_sha256=digest, screened_keys=8192,
                selected_questions=len(set(i for i, _ in ids)), previous_native_sha256=previous["native_sha256"],
                previous_default=Counter(previous["statuses"]), periodic=Counter(current["statuses"]), results=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous-python", type=Path)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--previous-worker", action="store_true")
    parser.add_argument("--worker", choices=("periodic", "math-verify"))
    args = parser.parse_args()
    if args.previous_worker:
        print(json.dumps(dataset_verdicts(json.load(sys.stdin), "auto")))
        return
    if args.worker:
        from trig import worker
        grade = None
        if args.worker == "periodic":
            from verimath import Verifier
            native = Verifier(answer_type="periodic", cache_size=0, workers=1)
            grade = lambda a, b: native.verify(a, b).equivalent
        pkg = "verimath" if args.worker == "periodic" else args.worker
        print(json.dumps(worker(pkg, json.load(sys.stdin), args.rounds, grade)))
        return
    if args.rounds < 1 or not args.output or (args.shard and not args.previous_python):
        parser.error("supply --output, positive --rounds and a previous interpreter for the replay")
    from verimath import _native
    rows = corpus()
    data = json.dumps(rows).encode()
    report = dict(pairs=len(rows), equivalent=sum(eq for _,_,eq in rows), rounds=args.rounds,
                  platform=platform.platform(), cpu=platform.processor(), python=platform.python_version(),
                  native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  inputs_sha256=sha256(data).hexdigest(), runs={},
                  dependencies={p: version(p) for p in ("psutil","sympy","lark","latex2sympy2-extended")})
    for engine in ("periodic","math-verify"):
        raw = subprocess.check_output([sys.executable, __file__, "--worker", engine, "--rounds", str(args.rounds)],
                                     input=data, timeout=180)
        report["runs"][engine] = json.loads(raw)
    if report["runs"]["periodic"]["outcomes"] != {"correct": len(rows)}:
        raise ValueError(report["runs"]["periodic"])
    if args.shard:
        report["development_sample"] = replay(args.shard, args.previous_python)
    args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
