"""Compare exact principal fourth roots and replay a pinned development sample."""
import argparse
from hashlib import file_digest, sha256
from itertools import islice
import json
from pathlib import Path
import platform
import random
import re
import subprocess
import sys

from trig import worker


def corpus():
    rows = []
    for n in (2, 3, 5, 7):
        root = rf"\sqrt[4]{{{n}}}"
        for a in (2, 3, 4):
            # Both positive operands have fourth power a^4*n.
            rows.append((rf"{a}\cdot {root}", rf"\sqrt[4]{{{a**4*n}}}"))
        # (r+1)(r-1)(r^2+1) = n-1.
        rows.append((rf"\frac{{1}}{{{root}+1}}",
                     rf"\frac{{({root}-1)\cdot(\sqrt{{{n}}}+1)}}{{{n-1}}}"))
    cases = [(key, actual + ("" if truth else r"+\frac{1}{101}"), truth)
             for key, actual in rows for truth in (True, False)]
    random.Random(1729).shuffle(cases)
    return cases


def sample(shard):
    from openr1_full import source
    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as f:
        digest = file_digest(f, "sha256").hexdigest()
    assert digest == manifest["shards"][0]["sha256"]
    rows = []
    for i, row in enumerate(islice(source(shard, ["answer", "generations"]), 4096)):
        if re.search(r"\\sqrt\s*\[\s*4\s*\]", row["answer"]):
            rows.extend([i, j, row["answer"], g] for j, g in enumerate(row["generations"]))
    return rows, dict(revision=manifest["revision"], shard_sha256=digest, first_questions=4096)


def invoke(python, mode, data):
    output = subprocess.check_output([python, __file__, "--worker", mode],
                                     input=json.dumps(data).encode(), timeout=240)
    return json.loads(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-python", type=Path)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--worker")
    args = parser.parse_args()
    if args.worker:
        data = json.load(sys.stdin)
        if args.worker == "replay":
            from verimath import Verifier
            grade = Verifier(completion=True)
            results = []
            for _, _, key, text in data:
                r = grade.verify(key, text)
                results.append([r.status, r.side])
        else:
            results = worker(args.worker, data, 3)
        print(json.dumps(results))
        return
    if not all((args.baseline_python, args.shard, args.output)):
        parser.error("supply --baseline-python, --shard and --output")
    cases = corpus()
    engines = {"stable": "verimath", "development": "verimath", "sympy": "sympy", "math-verify": "math-verify"}
    timings = {name: invoke(args.baseline_python if name == "stable" else sys.executable, engine, cases)
               for name, engine in engines.items()}
    assert timings["development"]["outcomes"] == {"correct": len(cases)}
    rows, selection = sample(args.shard)
    before = invoke(args.baseline_python, "replay", rows)
    after = invoke(sys.executable, "replay", rows)
    selection["generations"] = [
        dict(row=i, generation=j, key_sha256=sha256(key.encode()).hexdigest(),
             response_sha256=sha256(text.encode()).hexdigest(), stable=old, development=new)
        for (i, j, key, text), old, new in zip(rows, before, after, strict=True)
    ]
    from verimath import _native
    report = dict(rows=len(cases), equal=16, unequal=16, timed_sweeps=3,
                  corpus_sha256=sha256(json.dumps(cases).encode()).hexdigest(),
                  native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  python=platform.python_version(), platform=platform.platform(), cpu=platform.processor(),
                  controls=timings, development_sample=selection)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
