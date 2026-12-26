"""Pair public Python workloads in separate warmed processes. One CPU per serial worker."""

from __future__ import annotations

import gc
import json
import random
import statistics
import subprocess
import sys
import time
from collections import defaultdict

from replay import ROOT, SEED, load, stats, summary

# Validate both the syntax and the result outside each timing interval.
MATRIX = r"\begin{pmatrix}1&2\\3&4\end{pmatrix}*\begin{pmatrix}2&1\\1&2\end{pmatrix}"
CASES = [
    ("integer", {}, "731", "731"),
    ("zero", {}, "0000", "0"),
    ("fraction", {}, "1/2", "0.5"),
    ("tex", {}, r"\frac{1}{2}", "1/2"),
    ("decimal", {}, "123.125", "985/8"),
    ("smallDecimal", {}, "0.0000000000000000001", "1/10000000000000000000"),
    ("longDecimal", {}, "0.125000000000000000000000000001", "125000000000000000000000000001/10^30"),
    ("degree16", {}, "(x+1)^16", "(1+x)^16"),
    ("sparse", {}, "(x^8+1)^4", "(1+x^8)^4"),
    ("multi", {"variables": "x,y"}, "(x+2*y)^6", "(2*y+x)^6"),
    ("derivative", {"variables": "x,y"}, "diff(x/(x+y),x)", "y/(x+y)^2"),
    ("integral", {"variables": "x,y"}, "integrate(x*y,x,-1,2)", "3*y/2"),
    ("rational", {"answer_type": "rational_function"}, "(x^2-1)/(x-1)", "x+1, x!=1"),
    ("absolute", {}, "|2*x-1|<=3", "-1<=x<=2"),
    ("matrix", {"answer_type": "matrix"}, MATRIX, r"\begin{pmatrix}4&5\\10&11\end{pmatrix}"),
    ("large", {}, "(2^220+1)/3", "(2^220+1)/3"),
    ("mixed", {}, "(2^100+1)*2/7", "2*(2^100+1)/7"),
]


def prepare(stage):
    Verifier, native, proc = load(stage)
    tasks = {}
    for key, cfg, k, x in CASES:
        v = Verifier(**cfg, workers=1, cache_size=0)
        left, right = v.prepare(k), v.prepare(x)
        for kind, f, args in [
            ("verify", v.verify, (k, x)),
            ("parse", v.prepare, (k,)),
            ("prepared", left.verify, (x,)),
            ("both", left.compare, (right,)),
        ]:
            got = f(*args)
            if kind != "parse":
                assert got.equivalent is True, (stage, key, kind, got)
            tasks[f"{kind}.{key}"] = (f, args, 1)
    for label, topic in [("decimal", "123.125"), ("polynomial", "(x+1)^16")]:
        v = Verifier(workers=1, cache_size=32)
        assert v.verify(topic, topic).equivalent
        tasks[f"cached.{label}"] = (v.verify, (topic, topic), 1)
    # Fixed data with repetition and with diverse inputs. Keep returned lists observable.
    for nworkers in (1, 4):
        proc.cpu_affinity([4] if nworkers == 1 else [2, 4, 6, 8])
        for key, rows in [
            ("repeated", [(k, x) for _, cfg, k, x in CASES if not cfg] * 64),
            ("distinct", [(f"(x+{i})^4", f"({i}+x)^4") for i in range(1, 513)]),
        ]:
            v = Verifier(workers=nworkers, cache_size=32)
            for _ in range(2):
                assert all(out.equivalent for out in v.verify_batch(rows))
            tasks[f"batch{nworkers}.{key}"] = (v.verify_batch, (rows,), len(rows))
    proc.cpu_affinity([4])
    return native, proc, tasks


def worker(stage):
    native, proc, tasks = prepare(stage)
    gc.collect()
    gc.disable()
    ns = time.perf_counter_ns
    print(json.dumps([native, list(tasks)]), flush=True)
    parallel = False
    for line in sys.stdin:
        key, iterations, sampling = line.split()
        if parallel != key.startswith("batch4."):
            parallel = not parallel
            proc.cpu_affinity([2, 4, 6, 8] if parallel else [4])
        f, args, width = tasks[key]
        latency = []
        start_cpu = time.process_time_ns()
        active = ns()
        for i in range(int(iterations)):
            start = ns()
            result = f(*args)
            latency.append(ns() - start)
            del result
        # Batched call latency in microseconds, throughput per individual pair.
        active = ns() - active
        cpu = time.process_time_ns() - start_cpu
        stat = summary(latency)
        stat.update(width=width, per_s=stat["per_s"] * width, cpu_ns=cpu, active_ns=active)
        if sampling == "sustained":
            stat["cpu_pct"] = 100 * cpu / active
            stat["loop_per_s"] = width * len(latency) * 1e9 / active
            if width > 1:
                stat["raw_ns"] = latency
        print(json.dumps(stat), flush=True)


def main(name, n, stages, sustained):
    dest = ROOT / "measurements" / name
    dest.mkdir(parents=True, exist_ok=False)
    children = {}
    versions = {}
    rng = random.Random(SEED)
    collected = defaultdict(list)

    def bench(s, k, it):
        proc = children[s]
        print(k, it, "sustained" if sustained else "short", file=proc.stdin, flush=True)
        return json.loads(proc.stdout.readline())

    try:
        keys = None
        for s in stages:
            proc = subprocess.Popen(
                [sys.executable, "-B", __file__, "worker", s],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                text=True,
            )
            children[s] = proc
            versions[s], ks = json.loads(proc.stdout.readline())
            assert keys is None or ks == keys
            keys = ks
        if sustained:
            keys = [
                k
                for k in keys
                if k.startswith("batch")
                or k in ("both.longDecimal", "both.zero", "verify.fraction", "verify.degree16")
            ]
        repeats = {}
        for key in keys:
            med = statistics.median(
                bench(s, key, 2 if key.startswith("batch") else 50)["p50_us"] for s in stages
            )
            repeats[key] = max(
                2 if key.startswith("batch") else 24, min(24000, int(4000 / max(0.05, med)))
            )
            if sustained:
                if key.startswith("batch"):
                    repeats[key] = 256
                elif key.startswith("both."):
                    repeats[key] = 300_000
                else:
                    repeats[key] = 100_000 if key == "verify.fraction" else 4_096
        with (dest / "pairs.jsonl").open("w") as out:
            for cycle in range(-2, n):
                rng.shuffle(keys)
                for key in keys:
                    order = list(stages)
                    rng.shuffle(order)
                    data = {s: bench(s, key, repeats[key]) for s in order}
                    if cycle < 0:
                        continue
                    collected[key].append(data)
                    print(json.dumps({"round": cycle, "case": key, "stats": data}), file=out)
                if cycle % 5 == 0:
                    print(name, cycle, flush=True)
    finally:
        for p in children.values():
            p.stdin.close()
            assert p.wait() == 0
    result = {}
    for k, series in sorted(collected.items()):
        qs = ["per_s", "mean_us"]
        if repeats[k] >= 200:
            qs += ["p50_us", "p95_us"]
        if repeats[k] >= 1000:
            qs += ["p99_us"]
        if repeats[k] >= 10000:
            qs += ["p999_us"]
        if sustained:
            qs.extend(["loop_per_s", "cpu_pct"])
        info = {s: stats([(z[stages[0]], z[s]) for z in series], qs) for s in stages[1:]}
        result[k] = {
            "pairs_per_call": series[0][stages[0]]["width"],
            "comparison": info,
            "active_cpu_pct": {
                s: 100 * sum(z[s]["cpu_ns"] for z in series) / sum(z[s]["active_ns"] for z in series)
                for s in stages
            },
        }
        if sustained and k.startswith("batch"):
            result[k]["pooled_batch_latency"] = {
                s: summary([ns for z in series for ns in z[s]["raw_ns"]]) for s in stages
            }
        if not sustained:
            # Short trials can be smaller than the Windows process accounting tick.
            del result[k]["active_cpu_pct"]
    report = {
        "stages": stages,
        "versions": versions,
        "seed": SEED,
        "cycles": n,
        "repeats": repeats,
        "results": result,
    }
    (dest / "summary.json").write_text(json.dumps(report, indent=2))


if __name__ == "__main__":
    if sys.argv[1] == "worker":
        worker(sys.argv[2])
    else:
        sustained = sys.argv[-1] == "--sustained"
        main(sys.argv[1], int(sys.argv[2]), sys.argv[3:-1] if sustained else sys.argv[3:], sustained)
