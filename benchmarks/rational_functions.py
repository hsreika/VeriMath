"""Benchmark equality of rational expressions as partial functions on the real line."""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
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
    def frac(a, b):
        return rf"\frac{{{a}}}{{{b}}}"

    rows = []
    for n in (1, 2, 3, 4):
        u = f"(x-{n})"
        p = u + "^2-2"
        q = u + "^4-4"
        positive = u + "^4+" + u + "^2+1"
        another = u + "^2-3"
        nested = frac("1", frac("1", u))
        rows.extend([
            (frac(p, p), frac(q, q), True),  # q = p*(u^2+2)
            (frac(positive, positive), "1", True),
            (frac("x", u), frac("2x", rf"2\cdot{u}"), True),
            (nested, frac(u+"^2", u), True),
            (frac(p, p), "1", False),
            (nested, u, False),
            (frac("x", u), frac("x+1", u), False),
            (frac(another, another), frac(p, p), False),
        ])
    random.Random(1729).shuffle(rows)
    assert len(set(rows)) == 32
    return rows


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def sample(directory):
    from openr1_full import source
    from verimath import Verifier

    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    default = Verifier()
    graders = {name: Verifier(completion=True, answer_type=name) for name in ("auto", "rational_function")}
    records = []
    for shard, entry in enumerate(manifest["shards"][:2]):
        path = directory / Path(entry["path"]).name
        assert digest(path) == entry["sha256"]
        for row, item in enumerate(islice(source(path, ["answer", "generations"]), 4096)):
            key = item["answer"]
            if default.verify(key, key).message != "division by a nonconstant would require a domain analysis":
                continue
            for j, response in enumerate(item["generations"]):
                outcomes = {}
                for mode, grader in graders.items():
                    r = grader.verify(key, response)
                    outcomes[mode] = [r.status, r.side]
                records.append(dict(shard=shard, row=row, generation=j, outcomes=outcomes,
                                    key_sha256=sha256(key.encode()).hexdigest(),
                                    response_sha256=sha256(response.encode()).hexdigest()))
    return dict(revision=manifest["revision"], first_questions_per_shard=4096,
                shard_sha256=[s["sha256"] for s in manifest["shards"][:2]], generations=records,
                counts={mode: Counter(r["outcomes"][mode][0] for r in records) for mode in graders})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", choices=["auto", "rational_function", "math-verify"])
    parser.add_argument("--data", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    cases = corpus()
    if args.worker:
        if args.worker == "math-verify":
            result = worker("math-verify", cases, 3)
        else:
            from verimath import Verifier
            grade = Verifier(answer_type=args.worker, workers=1, cache_size=0)
            result = worker("verimath", cases, 3, lambda a, b: grade.verify(a, b).equivalent)
        print(json.dumps(result))
        return
    if args.data is None or args.output is None:
        parser.error("supply --data and --output")
    from verimath import _native
    runs = {mode: json.loads(subprocess.check_output([sys.executable, __file__, "--worker", mode],
                                                      timeout=240))
            for mode in ("auto", "rational_function", "math-verify")}
    assert runs["rational_function"]["outcomes"] == {"correct": len(cases)}
    data = dict(controls=runs, pairs=len(cases), equal=sum(r[2] for r in cases), timed_sweeps=3,
                corpus_sha256=sha256(json.dumps(cases).encode()).hexdigest(),
                native_sha256=digest(Path(_native.__file__)), development_sample=sample(args.data),
                python=platform.python_version(), platform=platform.platform(), cpu=platform.processor(),
                dependencies={p: version(p) for p in ("sympy", "pyarrow", "psutil", "latex2sympy2-extended")})
    args.output.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print({mode: r["outcomes"] for mode, r in runs.items()}, data["development_sample"]["counts"])


if __name__ == "__main__":
    main()
