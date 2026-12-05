"""Compare real solution sets and replay stable nonlinear diagnostics on development shards 0 and 1."""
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

from fourth_roots import invoke
from openr1_compare import HERE, digest
from openr1_full import source
from verimath import Verifier, _native
from verimath.openr1 import _choices


def corpus():
    import sympy as sp

    x = sp.Symbol("x")
    forms = [(2*x+1, x-1, 1), (3*x-2, 2*x+5, -1), (3*x+2, 3*x+2, 1), (x-1, x-1, -1)]
    pairs = []
    for first, second, sign in forms:
        expanded = sp.latex(sp.expand(sign*first*second))
        factored = ("-" if sign < 0 else "") + "".join(
            rf"\left({sp.latex(factor)}\right)" for factor in (first, second))
        pairs.append((expanded, factored))
    pairs.append(("x^{2}-4x+5", r"\left(x-2\right)^{2}+1"))
    complements = {"=": r"\ne", r"\ne": "=", "<": r"\ge", r"\le": ">", ">": r"\le", r"\ge": "<"}
    rows = [(left+op+"0", right+(op if truth else complements[op])+"0", truth)
            for left, right in pairs for op in complements for truth in (True, False)]
    # With real roots, changing just endpoint inclusion changes the solution.
    for left, right in pairs[:4]:
        rows.extend([(left+r"\le0", right+"<0", False), (left+r"\le0", r"0\ge "+right, True)])
    assert len({(key, actual) for key, actual, _ in rows}) == len(rows)
    random.Random(1729).shuffle(rows)
    return rows


def select(path):
    verifier = Verifier(workers=1)
    selected = []
    count = 0
    for count, row in enumerate(source(path, ["answer"]), start=1):
        key = row["answer"]
        result = verifier.verify(key, key)
        if result.side == "expected" and result.message == "relation difference must be affine":
            selected.append(count - 1)
    return dict(questions=count, selected=selected, version=version("verimath"), native_sha256=digest(_native.__file__))


def replay(path, expected_hash, baseline_python):
    if digest(path) != expected_hash:
        raise ValueError(f"incorrect development shard: {path.name}")
    selected = json.loads(subprocess.check_output([baseline_python, __file__, "--select", path]))
    assert selected["version"] == "0.1.1"
    indices = set(selected["selected"])
    rows = []
    for index, row in enumerate(source(path, ["problem", "answer", "question_type", "generations"])):
        if index in indices:
            # The selected keys are equations. Confirm the importer's normal math rubric.
            assert row["question_type"] != "MCQ" or _choices(row["problem"], row["answer"]) is None
            rows.extend((index, gen, row["answer"], text) for gen, text in enumerate(row["generations"]))
    old = invoke(baseline_python, "replay", rows)
    new = invoke(sys.executable, "replay", rows)
    selected["generations"] = [
        dict(row=i, generation=j, key_sha256=sha256(key.encode()).hexdigest(),
             response_sha256=sha256(text.encode()).hexdigest(), published=a, development=b)
        for (i, j, key, text), a, b in zip(rows, old, new, strict=True)
    ]
    selected["shard_sha256"] = expected_hash
    return selected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = corpus()
    runs = {}
    for label, python, engine in [("published", args.baseline_python, "verimath"),
                                  ("development", sys.executable, "verimath"),
                                  ("math-verify", sys.executable, "math-verify")]:
        runs[label] = invoke(python, engine, rows)
    assert runs["development"]["outcomes"] == {"correct": len(rows)}
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    sample = [replay(args.directory/Path(shard["path"]).name, shard["sha256"], args.baseline_python)
              for shard in manifest["shards"][:2]]
    report = dict(controls=runs, pairs=len(rows), equal=sum(truth for _, _, truth in rows),
                  corpus_sha256=sha256(json.dumps(rows).encode()).hexdigest(), timed_sweeps=3,
                  native_sha256=digest(_native.__file__), platform=platform.platform(), cpu=platform.processor(),
                  python=platform.python_version(), dependencies={p: version(p) for p in
                  ("pyarrow", "psutil", "sympy", "latex2sympy2-extended")},
                  dataset_revision=manifest["revision"], development_shards=sample)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for label, result in runs.items():
        print(label, result["outcomes"])
    print("Development field sample:", Counter(g["development"][0] for shard in sample for g in shard["generations"]))


if __name__ == "__main__":
    if sys.argv[1:2] == ["--select"]:
        print(json.dumps(select(Path(sys.argv[2]))))
    else:
        main()
