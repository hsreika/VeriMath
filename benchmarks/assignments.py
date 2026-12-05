"""Check named scalar answers against exact substitution and a development sample."""
import argparse
from collections import Counter
from fractions import Fraction as F
from hashlib import file_digest, sha256
from itertools import islice
import json
from pathlib import Path
import platform
import re
from statistics import median
from time import perf_counter_ns

from openr1_full import source
from run import stats
from verimath import Verifier, _native


def submission(fields, boxed):
    if boxed:
        return "Final: " + " and ".join(rf"\({name}=\boxed{{{value}}}\)" for name, value in fields) + "."
    return "Final: " + ";".join(f"{name}={value}" for name, value in fields) + "."


def systems(boxed):
    pairs = []
    for i in range(1, 17):
        # Matrix [[i,1],[1,-i]] has determinant -i²-1, so the solution is unique.
        x, y = F(i-7, 5), F(3-i, 7)
        a, b = i*x+y, x-i*y
        key = f"x={(i*a+b)/(i*i+1)},y={(a-i*b)/(i*i+1)}"
        for u, v in [(x, y), (x, y+F(1, 101))]:
            label = (i*u+v == a and u-i*v == b)
            pairs.append((key, submission([("y", v), ("x", u)], boxed), label))
        pairs.append((key, submission([("x", x)], boxed), None))
    return pairs


def timing(boxed):
    grader = Verifier(assignments="x,y", completion=True, cache_size=0, workers=1)
    rows = systems(boxed)
    times, sweeps = [], []
    for trial in range(21):
        counts = Counter()
        start = perf_counter_ns()
        for key, actual, label in rows:
            begin = perf_counter_ns()
            verdict = grader.verify(key, actual)
            elapsed = perf_counter_ns() - begin
            assert verdict.equivalent is label, (key, actual, label, verdict.status)
            counts[verdict.status] += 1
            if trial:
                times.append(elapsed)
        if trial:
            sweeps.append(perf_counter_ns()-start)
    return dict(systems=16, rows=len(rows), counts=counts, latency=stats(times),
                timed_sweeps=20, pairs_per_second=round(len(rows)*1e9/median(sweeps)))


def development(shard):
    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    assert digest == manifest["shards"][0]["sha256"]
    candidates = []
    checks = {}
    reconstructed = {}
    # Declarations come from the reviewed question text. Preserve its original
    # stored key, including the missing field names in row 564.
    declarations = {564: "a,b,c", 582: "p,q"}
    for i, row in enumerate(islice(source(shard, ["answer", "generations"]), 1024)):
        key = row["answer"]
        if len(re.findall(r"(?<![<>])=", key)) >= 2 and ("," in key or ";" in key):
            candidates.append(i)
        if i in declarations:
            v = Verifier(assignments=declarations[i], completion=True)
            verdicts = [v.verify(key, text) for text in row["generations"]]
            checks[i] = dict(fields=declarations[i], key_sha256=sha256(key.encode()).hexdigest(),
                             generation_sha256=[sha256(text.encode()).hexdigest() for text in row["generations"]],
                             statuses=[r.status for r in verdicts], sides=[r.side for r in verdicts])
            if i == 564:
                assert all(r.equivalent is None and r.side == "expected" for r in verdicts)
                reference = "a=-7,b=1,c=6"
                repaired = [v.verify(reference, text) for text in row["generations"]]
                assert [r.equivalent for r in repaired] == [True, True]
                reconstructed[i] = dict(reference=reference, statuses=[r.status for r in repaired])
            elif i == 582:
                assert [r.equivalent for r in verdicts] == [None, True]
    assert set(checks) == set(declarations)
    return dict(revision=manifest["revision"], shard_sha256=digest, first_questions=1024,
                candidate_rows=candidates, reviewed_examples=checks, independent_reference_replay=reconstructed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = dict(python=platform.python_version(), platform=platform.platform(), cpu=platform.processor(),
                  native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  plain_completion=timing(False), boxed_completion=timing(True), development=development(args.shard))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
