"""Randomized paired Rust coefficient measurements + direct Windows Blood run."""

import collections
import hashlib
import json
import os
import random
import statistics as st
import subprocess
import sys

import psutil
from replay import ROOT, SEED, stats

RUST_KEYS = ["add", "sub", "mul", "div", "cmp"]
CHECK = {"add": 12303689, "sub": 12592634, "mul": 10546881, "div": 13987680}


def program(stage):
    return (
        ROOT / "blood/comparison/bench.exe"
        if stage == "blood"
        else ROOT / "probes" / stage / "arithmetic/timing.exe"
    )


def setup(engines):
    psutil.Process().cpu_affinity([4])
    return {stage: hashlib.sha256(program(stage).read_bytes()).hexdigest() for stage in engines}


def clocked(proc, kind, op, reps):
    print(kind, op, reps, file=proc.stdin, flush=True)
    row = proc.stdout.readline()
    label, r, ns, _ = row.strip().split()
    assert label == op and int(r) == reps
    n = 256 if kind in ("large", "largeint", "mixed") else 4096
    return int(ns) / (n * reps)


def do_cli(stage, op, reps):
    row = subprocess.check_output([program(stage), str(reps), op], text=True)
    label, r, ns, checksum = row.strip().split()
    assert label == op and int(r) == reps and int(checksum) == reps * CHECK[op], row
    return int(ns) / (4096 * reps)


def main(name, count, stages, blood=False):
    dest = ROOT / "measurements" / name
    dest.mkdir(exist_ok=False, parents=True)
    versions = setup(stages)
    workers = {}
    rng = random.Random(SEED)
    data = collections.defaultdict(list)
    sizes = {}
    if blood:
        cases = [("checksum", op) for op in CHECK]
    else:
        cases = [
            (kind, op)
            for kind in ("fraction", "integer", "cross", "dyadic", "wide", "largeint", "mixed", "large")
            for op in RUST_KEYS
        ]
        cases.extend((k, op) for k in ("fraction", "wide") for op in ("normalize", "gcd", "euclid"))
        cases.append(("integer", "switch"))
        if os.getenv("VM_PRODUCT_ONLY"):
            cases = [
                (k, o)
                for k, o in cases
                if o in ("mul", "div") and k in ("fraction", "integer", "cross", "dyadic", "wide")
            ]
    try:
        if not blood:
            for stage in stages:
                proc = subprocess.Popen(
                    [program(stage)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
                )
                workers[stage] = proc
                sizes[stage] = proc.stdout.readline().strip()
                assert sizes[stage], stage
        # Separate pilots to select >=2 ms for typical Rust kernels.
        reps = {}
        for kind, op in cases:
            if blood:
                for s in stages:
                    do_cli(s, op, 4)
                reps[kind, op] = 80
            else:
                fastest = min(clocked(workers[s], kind, op, 2) for s in stages)
                reps[kind, op] = min(
                    256,
                    max(
                        1,
                        int(
                            2200000
                            / max(1, fastest)
                            / (256 if kind in ("mixed", "largeint", "large") else 4096)
                        ),
                    ),
                )
        print(sizes, flush=True)
        for cycle in range(-2, count):
            shuffled = cases.copy()
            rng.shuffle(shuffled)
            for kind, op in shuffled:
                order = list(stages)
                rng.shuffle(order)
                r = reps[kind, op]
                timings = {}
                for stage in order:
                    timings[stage] = (
                        do_cli(stage, op, r) if blood else clocked(workers[stage], kind, op, r)
                    )
                if cycle < 0:
                    continue
                record = {"round": cycle, "kind": kind, "op": op, "repeats": r, "ns_per_op": timings}
                data[kind + "." + op].append(timings)
                with (dest / "pairs.jsonl").open("a") as log:
                    log.write(json.dumps(record) + "\n")
            if (cycle + 1) % 6 == 0:
                print(cycle, flush=True)
    finally:
        for s, p in workers.items():
            p.stdin.close()
            assert p.wait() == 0
    summary = {}
    for scenario, pairs in sorted(data.items()):
        medians = {s: st.median(p[s] for p in pairs) for s in stages}
        diffs = {
            s: stats([[{"ns": p[stages[0]]}, {"ns": p[s]}] for p in pairs], ["ns"])["ns"]
            for s in stages[1:]
        }
        summary[scenario] = {"ns": medians, "paired": diffs}
        print(scenario, " ".join(f"{x:.2f}" for x in medians.values()), flush=True)
    doc = {
        "stages": stages,
        "seed": SEED,
        "cycles": count,
        "versions": versions,
        "sizes": sizes,
        "summary": summary,
    }
    (dest / "summary.json").write_text(json.dumps(doc, indent=2))


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]), sys.argv[3:], "blood" in sys.argv)
