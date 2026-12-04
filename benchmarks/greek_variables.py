"""Measure declared-variable spellings and inspect a fixed development sample."""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
import re
import statistics
from time import perf_counter_ns

from openr1_full import source
from openr1_gaps import GREEK
from run import stats
from verimath import Verifier, _native
from verimath.openr1 import _choices


def spellings(variable, written):
    grader = Verifier(variable=variable, cache_size=0, workers=1)
    rows = []
    for n in range(1, 5):
        for offset in (0, 1):
            rows.append((f"({variable}+{n})^2", f"{written}^2+{2*n}{written}+{n*n+offset}", offset == 0))
            rows.append((f"{variable} in [0,{n})", f"0{'<' if offset else '≤'}{written}<{n}", offset == 0))
    times, sweeps = [], []
    for trial in range(21):
        start = perf_counter_ns()
        for key, actual, equal in rows:
            begin = perf_counter_ns()
            result = grader.verify(key, actual)
            elapsed = perf_counter_ns() - begin
            assert result.equivalent is equal, (key, actual, result.status)
            if trial:
                times.append(elapsed)
        if trial:
            sweeps.append(perf_counter_ns() - start)
    return dict(correct=len(rows), equal=8, unequal=8, latency=stats(times),
                pairs_per_second=round(len(rows)*1e9/statistics.median(sweeps)))


def sample(shard):
    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    assert digest == manifest["shards"][0]["sha256"]
    reviewed, statuses = [], Counter()
    fields = ["problem", "answer", "question_type", "generations"]
    for index, row in enumerate(islice(source(shard, fields), 1024)):
        symbols = sorted(set(re.findall(r"\\([A-Za-z]+)", row["answer"])) & GREEK)
        if symbols:
            choices = _choices(row["problem"], row["answer"]) if row["question_type"] == "MCQ" else None
            grader = Verifier(completion=True, choices=choices)
            for text in row["generations"]:
                statuses[grader.verify(row["answer"], text).status] += 1
            reviewed.append(dict(row=index, symbols=symbols, generations=len(row["generations"])))
    return dict(revision=manifest["revision"], shard_sha256=digest, first_questions=1024,
                matching_keys=reviewed, default_rubric_statuses=statuses)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = dict(native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  python=platform.python_version(), platform=platform.platform(), cpu=platform.processor(),
                  pyarrow=version("pyarrow"), trials=20,
                  spellings={label: spellings(symbol, text) for label, symbol, text in
                             [("ASCII", "x", "x"), ("Unicode", "θ", "θ"), ("TeX", "θ", r"\theta")]},
                  development=sample(args.shard))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
