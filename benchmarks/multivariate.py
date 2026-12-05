"""Small exact-polynomial comparison and optional reviewed OpenR1 development replay."""
import argparse
import hashlib
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
import random
import subprocess
import sys

from trig import worker


def corpus():
    import sympy as sp

    x, y, z = sp.symbols("x y z")
    rows = []
    for k in range(2, 6):
        for expr in ((x+k*y)**2, (x+y)*(x-k*y), ((x-y)/k+y)**3, (x+y+z)*(x-y-k*z)):
            for delta in (0, x*y*(x-y)):
                candidate = sp.expand(expr + delta)
                equal = sp.Poly(expr-candidate, x, y, z, domain=sp.QQ).is_zero
                rows.append((sp.latex(expr, mul_symbol="dot"), sp.latex(candidate, mul_symbol="dot"), equal))
    assert len(set(rows)) == 32 and sum(equal for _, _, equal in rows) == 16
    random.Random(1729).shuffle(rows)
    return rows


# Zero-based indices on development shard 0. The source prompts ask for a
# formula. A factorization exercise is excluded because presentation matters.
REVIEWED = {655: "a,b", 892: "a,b", 1424: "n,p", 1741: "x,y", 2054: "m,n"}


def sample(shard):
    from openr1_full import source
    from verimath import Verifier

    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    entry = manifest["shards"][0]
    with shard.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    if digest != entry["sha256"]:
        raise ValueError("expected pinned OpenR1 development shard zero")
    default = Verifier(completion=True)
    results = []
    for i, row in enumerate(islice(source(shard, ["answer", "generations"]), max(REVIEWED)+1)):
        if i in REVIEWED:
            grader = Verifier(variables=REVIEWED[i], completion=True)
            for j, response in enumerate(row["generations"]):
                result = grader.verify(row["answer"], response)
                results.append(dict(row=i, generation=j, variables=REVIEWED[i], status=result.status,
                                    side=result.side, message=result.message,
                                    default=default.verify(row["answer"], response).status))
    return dict(revision=manifest["revision"], shard_sha256=digest, results=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--shard", type=Path, help="pinned development shard 0")
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--worker", choices=("verimath", "math-verify"))
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("rounds must be positive")
    if args.worker:
        grade = None
        if args.worker == "verimath":
            from verimath import Verifier
            v = Verifier(variables="x,y,z", cache_size=0, workers=1)
            def grade(a, b):
                return v.verify(a, b).equivalent
        print(json.dumps(worker(args.worker, json.load(sys.stdin), args.rounds, grade)))
        return
    if not args.output:
        parser.error("provide --output")
    data = json.dumps(corpus()).encode()
    from verimath import _native
    report = dict(rows=32, equal=16, unequal=16, rounds=args.rounds, platform=platform.platform(),
                  cpu=platform.processor(), python=platform.python_version(), sympy=version("sympy"),
                  corpus_sha256=hashlib.sha256(data).hexdigest(),
                  native_sha256=hashlib.sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  dependencies={p: version(p) for p in ("latex2sympy2-extended", "psutil")}, runs={})
    for engine in ("verimath", "math-verify"):
        output = subprocess.check_output([sys.executable, __file__, "--worker", engine,
                                          "--rounds", str(args.rounds)], input=data, timeout=180)
        report["runs"][engine] = json.loads(output)
    if report["runs"]["verimath"]["outcomes"] != {"correct": 32}:
        raise AssertionError(report["runs"]["verimath"]["outcomes"])
    if args.shard:
        report["development_sample"] = sample(args.shard)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
