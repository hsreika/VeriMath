"""Measure full multiple-choice completion latency on a fixed development sample."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import platform
import statistics
import subprocess
import sys
from time import perf_counter_ns


def sample(directory):
    from choice_conclusions import partitions
    from openr1_full import question_id
    from openr1_gaps import development_rows
    from verimath.openr1 import _choices

    revision, paths, dev = partitions(directory)
    rows, used = [], set()
    for shard in (0, 6, 12, 19):
        start = len(rows)
        for row in development_rows(paths[shard], shard, dev):
            q = question_id(row["problem"])
            if row["question_type"] != "MCQ" or q in used or not row["generations"]:
                continue
            alphabet = _choices(row["problem"], row["answer"])
            if not alphabet:
                continue
            used.add(q)
            rows.append([alphabet, row["answer"], row["generations"][0]])
            if len(rows) == start + 64:
                break
        if len(rows) != start + 64:
            raise ValueError("expected 64 distinct declared-choice questions from each shard")
    return revision, rows


def measure(rows):
    from trig import peak_memory
    from verimath import Verifier
    graders = {a: Verifier(choices=a, completion=True, workers=1, cache_size=0) for a in {r[0] for r in rows}}
    samples, sweeps = [], []
    for sweep in range(8):
        statuses = []
        begin = perf_counter_ns()
        for alphabet, key, response in rows:
            start = perf_counter_ns()
            statuses.append(graders[alphabet].verify(key, response).status)
            if sweep:
                samples.append(perf_counter_ns() - start)
        if sweep:
            sweeps.append(perf_counter_ns() - begin)
    samples.sort()
    return dict(decision_sha256=sha256(json.dumps(statuses).encode()).hexdigest(), counts=Counter(statuses),
                median_us=round(statistics.median(samples) / 1000, 2),
                p95_us=round(samples[(95 * len(samples) + 99) // 100 - 1] / 1000, 2),
                pairs_per_second=round(len(rows) * 1e9 / statistics.median(sweeps), 1),
                peak_rss_mib=peak_memory())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", nargs="?", type=Path)
    parser.add_argument("--previous-python", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--worker", action="store_true")
    args = parser.parse_args()
    if args.worker:
        print(json.dumps(measure(json.load(sys.stdin))))
        return
    if not all((args.directory, args.previous_python, args.output)):
        parser.error("supply the corpus directory, previous interpreter and output")
    revision, rows = sample(args.directory)
    inputs = json.dumps(rows).encode()
    runs = {"previous": [], "development": []}
    for name in ("previous", "development", "development", "previous",
                 "development", "previous", "previous", "development"):
        exe = args.previous_python if name == "previous" else sys.executable
        result = json.loads(subprocess.check_output([exe, __file__, "--worker"], input=inputs, timeout=120))
        runs[name].append(result)
    if len({r["decision_sha256"] for group in runs.values() for r in group}) != 1:
        raise ValueError("the two engines do not give identical verdicts on the timing sample")
    metrics = ("median_us", "p95_us", "pairs_per_second", "peak_rss_mib")
    summary = {name: {m: statistics.median(r[m] for r in group) for m in metrics} for name, group in runs.items()}
    report = dict(dataset_revision=revision, partition="development", generations=len(rows), timed_sweeps=7,
                  platform=platform.platform(), python=platform.python_version(), corpus_sha256=sha256(inputs).hexdigest(),
                  median_over_processes=summary, runs=runs)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
