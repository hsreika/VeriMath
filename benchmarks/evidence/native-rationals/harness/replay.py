"""Validate development-only replay, including exact diagnostics. No raw shards."""

from __future__ import annotations

import gc
import gzip
import json
import os
import random
import subprocess
import sys
import time
from array import array
from collections import Counter
from contextlib import ExitStack, nullcontext
from hashlib import sha256
from itertools import islice
from pathlib import Path
from statistics import median

import psutil

ROOT = Path(__file__).resolve().parent
D = Path(os.getenv("VERIMATH_DEV_CACHE", ROOT / "inputs"))
DEV = "a4a38178b8e5a35eec7c8c388f5ce5bf7fb475ece81370759d24049168ff2ddb"
SAMPLE = "6a05746095831704349690e903c980cd3d7d030504095094f7fab533efc95420"
OUTPUT = {
    "standard": "3825d30905361f39d49e1767dddfcd5551a0754344ce0544d93bc27b20dbc138",
    "mapped": "42ebee28195069528981ab789398f9314d2e097baae6f391d70a0cd116db5f3f",
}
ADAPTER = "bfc3d1155856b44333ba76aca98c7d5b9488aa6c11e7f2d8a020d944925bffd9"


def load(stage, cpus=(4,)):
    """Select only a locally built extension, with the recorded adapter."""

    if not __debug__:
        raise RuntimeError("Enable Python assertions")
    proc = psutil.Process()
    proc.cpu_affinity(list(cpus))
    where = ROOT / "builds" / stage
    sys.path.insert(0, str(where))
    from verimath import Verifier, _native, openr1

    file = Path(_native.__file__)
    assert where in file.parents
    native = sha256(file.read_bytes()).hexdigest()
    assert native == json.loads((where / "build.json").read_bytes())["_native.dll"]["sha256"]
    assert sha256(Path(openr1.__file__).read_bytes()).hexdigest() == ADAPTER
    return Verifier, native, proc


def pack(row):
    return (json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n").encode()


def summary(ns):
    t = sorted(ns)
    n = len(t)
    return {
        "n": n,
        "verify_s": sum(t) / 1e9,
        "per_s": n * 1e9 / sum(t),
        "mean_us": sum(t) / 1e3 / n,
        "p50_us": t[n // 2] / 1000,
        "p95_us": t[n * 95 // 100] / 1000,
        "p99_us": t[n * 99 // 100] / 1000,
        "p999_us": t[n * 999 // 1000] / 1000,
    }


def payload(r):
    return [r.status, r.side, r.offset, r.message, r.witness]


def sample():
    h = sha256()
    with (D / "perf9.jsonl").open("rb") as f:
        for row in f:
            h.update(row)
            c, k, x, _, _, _ = json.loads(row)
            yield c, k, x
    assert h.hexdigest() == SAMPLE


def replay(stage):
    verifier, native, _proc = load(stage)
    from verimath.openr1 import _boxed_label, _choice_value_key, _choices

    out = ROOT / "builds" / stage
    baseline = ROOT / "builds" / "old" / "validation.jsonl.gz"
    engines = {mode: {} for mode in OUTPUT}
    counts = {mode: Counter() for mode in OUTPUT}
    diff = {mode: Counter() for mode in OUTPUT}
    hashes = {mode: sha256() for mode in OUTPUT}
    times = {mode: [] for mode in OUTPUT}

    def engine(mode, c):
        if c not in engines[mode]:
            engines[mode][c] = verifier(choices=c, completion=True, workers=1).verify
        return engines[mode][c]

    # A separate warm-up, without polluting either reference cache.
    warm = verifier(completion=True, workers=1)
    for _ in range(256):
        warm.verify("1/2", r"Answer: \boxed{0.5}")
    clock = time.perf_counter_ns
    start = time.perf_counter()
    seen = rows = eligible = routes = 0
    fhash = sha256()
    sample_hash = sha256()
    previous = None
    gc.collect()
    mixed = Counter()
    with (
        gzip.open(baseline, "rb") if stage != "old" else nullcontext() as ref,
        (D / "dev9.jsonl").open("rb") as inp,
        gzip.open(out / "validation.jsonl.gz", "wb", compresslevel=1) as results,
        (out / "differences.jsonl").open("wb") as changed,
    ):
        for row in inp:
            fhash.update(row)
            i, j, c, key, problem, t, gens, rr = json.loads(row)
            assert previous is None or previous < (i, j)
            previous = i, j
            if j == 0 and i % 5 == 0:
                print("shard", i, seen, round(time.perf_counter() - start, 2), flush=True)
            rows += 1
            mixed[i] += 1
            assert c == (_choices(problem, key) if t == "MCQ" else None)
            mapping = _choice_value_key(problem, key) if t == "MCQ" and c is None else None
            eligible += bool(mapping)
            for g, (x, prior) in enumerate(zip(gens, rr, strict=True)):
                if sha256(f"{i}/{j}/{g}".encode()).digest()[0] < 16:
                    sample_hash.update(pack((c, key, x, problem, t, prior[0])))
                route = mapping if mapping and _boxed_label(x) else None
                routes += bool(route)
                dest, alt = route or (c, key)
                k = (i, j, g)
                if ref:
                    match = json.loads(next(ref))
                    assert tuple(match[:3]) == k
                answers = {}
                for mode in ("standard", "mapped") if seen % 2 == 0 else ("mapped", "standard"):
                    opt = mode == "mapped"
                    f = engine(mode, dest if opt else c)
                    expected = alt if opt else key
                    a = clock()
                    result = f(expected, x)
                    elapsed = clock() - a
                    times[mode].append(elapsed)
                    z = payload(result)
                    answers[mode] = z
                    counts[mode][z[0]] += 1
                    hashes[mode].update(pack((*k, *z)))
                    if ref:
                        prev = match[4 if opt else 3]
                        if z != prev:
                            decided = {"equivalent", "not_equivalent"}
                            was, now = prev[0] in decided, z[0] in decided
                            diff[mode]["changed"] += 1
                            diff[mode]["lost"] += was and not now
                            diff[mode]["new"] += now and not was
                            diff[mode]["reversed"] += was and now and z[0] != prev[0]
                            diff[mode]["diagnostic_or_witness"] += z[1:] != prev[1:]
                            changed.write(pack((*k, mode, prev, z)))
                results.write(pack((*k, answers["standard"], answers["mapped"])))
                seen += 1
        if ref:
            assert next(ref, None) is None
    assert fhash.hexdigest() == DEV and sample_hash.hexdigest() == SAMPLE
    assert rows == 217148 and seen == 440433 and mixed[18] == 3275
    report = {
        "stage": stage,
        "native": native,
        "adapter": ADAPTER,
        "dev": DEV,
        "sample": SAMPLE,
        "rows": rows,
        "eligible_rows": eligible,
        "routed_generations": routes,
        "elapsed_s": time.perf_counter() - start,
        "totals": counts,
        "results": {m: summary(r) for m, r in times.items()},
        "comparison": {
            m: {k: diff[m][k] for k in ("changed", "lost", "new", "reversed", "diagnostic_or_witness")}
            for m in OUTPUT
        },
        "digests": {m: h.hexdigest() for m, h in hashes.items()},
    }
    (out / "validation.json").write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=2))
    assert report["digests"] == OUTPUT and not any(diff.values())


BLOCK = 1024
SEED = 20261226


def warm_worker(stage):
    """Revisit the entire selection three times before timing in 1,024-call blocks."""
    Verifier, native, proc = load(stage)
    verify = {}
    cases = []
    for c, k, x in sample():
        if c not in verify:
            verify[c] = Verifier(choices=c, completion=True, workers=1).verify
        cases.append((verify[c], k, x))
    assert len(cases) == 27553
    gc.collect()
    gc.disable()
    for _ in range(3):
        for f, k, x in cases:
            f(k, x)
    ns = time.perf_counter_ns
    print(len(cases), flush=True)
    for line in sys.stdin:
        idx = int(line)
        if idx == 0:
            latency = []
            process_ns = time.process_time_ns()
            active = 0
        batch = cases[idx : idx + BLOCK]
        begin = ns()
        for f, k, x in batch:
            start = ns()
            _result = f(k, x)
            latency.append(ns() - start)
        active += ns() - begin
        if len(latency) == len(cases):
            cpu = time.process_time_ns() - process_ns
            stat = summary(latency)
            info = proc.memory_info()
            stat.update(
                stage=stage,
                native=native,
                peak_MiB=getattr(info, "peak_wset", info.rss) / 2**20,
                rss_MiB=info.rss / 2**20,
                cpu_s=cpu / 1e9,
                active_s=active / 1e9,
                active_cpu_pct=100 * cpu / active,
            )
            if os.getenv("VM_LATENCIES"):
                with (ROOT / "measurements" / os.environ["VM_LATENCIES"] / (stage + ".jsonl")).open(
                    "a"
                ) as raw:
                    raw.write(json.dumps(latency) + "\n")
            print(json.dumps(stat), flush=True)
        else:
            print("ok", flush=True)


def confidence(values, seed=SEED):
    # Adjacent paired trials can drift together. Resample circular runs.
    rng = random.Random(seed)
    n = len(values)
    if n < 6:
        return [min(values), max(values)]
    block = round(n ** (1 / 3))
    dist = sorted(
        median(
            [
                values[(i + j) % n]
                for i in rng.choices(range(n), k=(n + block - 1) // block)
                for j in range(block)
            ][:n]
        )
        for _ in range(6000)
    )
    return [dist[150], dist[5849]]


def stats(pairs, keys):
    out = {}
    for k in keys:
        series = [[p[i][k] for p in pairs] for i in (0, 1)]
        deltas = [100 * (b / a - 1) for a, b in zip(*series)]
        md = median(deltas)
        out[k] = {
            "a": median(series[0]),
            "b": median(series[1]),
            "paired_percent": md,
            "interval": confidence(deltas),
            "mad_pp": median(abs(d - md) for d in deltas),
            "minimum": min(deltas),
            "maximum": max(deltas),
        }
    return out


def warm(name, rounds, *stages):
    if psutil.virtual_memory().available < 3 * 2**30:
        raise MemoryError("Use blocked replay while free physical memory is below 3 GiB")
    dest = ROOT / "measurements" / name
    dest.mkdir(exist_ok=False, parents=True)
    if os.getenv("VM_LATENCIES"):
        os.environ["VM_LATENCIES"] = name
    rng = random.Random(SEED)
    procs = []
    pairs = []
    assert len(stages) == 2
    print("pairs", name, rounds, stages, flush=True)
    try:
        for stage in stages:
            p = subprocess.Popen(
                [sys.executable, "-B", __file__, "warm-worker", stage],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                text=True,
            )
            procs.append(p)
            assert p.stdout.readline().strip() == "27553"
        psutil.cpu_percent()
        for i in range(rounds):
            block_order = []
            pair = [None, None]
            for idx in range(0, 27553, BLOCK):
                first = rng.randrange(2)
                block_order.append(first)
                for j in (first, 1 - first):
                    p = procs[j]
                    print(idx, file=p.stdin, flush=True)
                    answer = p.stdout.readline().strip()
                    if answer == "ok":
                        continue
                    pair[j] = json.loads(answer)
            assert all(pair)
            pairs.append(pair)
            freq = psutil.cpu_freq()
            data = {
                "i": i,
                "start": block_order,
                "cpu_load_pct": psutil.cpu_percent(),
                "clock_reported_MHz": freq.current if freq else None,
                "free_MiB": psutil.virtual_memory().available // 2**20,
                "unix_time": time.time(),
                "pair": pair,
            }
            with (dest / "pairs.jsonl").open("a") as f:
                f.write(json.dumps(data) + "\n")
            if i == 0 or (i + 1) % 8 == 0:
                print(i, [(round(z["per_s"]), z["p99_us"]) for z in pair], flush=True)
    finally:
        for p in procs:
            p.stdin.close()
            assert p.wait() == 0
    out = stats(
        pairs, ["per_s", "mean_us", "p50_us", "p95_us", "p99_us", "p999_us", "active_s", "cpu_s"]
    )
    results = {
        "stages": stages,
        "rounds": rounds,
        "seed": SEED,
        "block": BLOCK,
        "peak_MiB": [max(p[i]["peak_MiB"] for p in pairs) for i in (0, 1)],
        "metrics": out,
    }
    (dest / "summary.json").write_text(json.dumps(results, indent=2))
    for k, d in out.items():
        print(
            k,
            *[round(d[s], 3) for s in ("a", "b", "paired_percent")],
            [round(x, 2) for x in d["interval"]],
        )


def inputs(full, block):
    if not full:
        it = sample()
        while batch := list(islice(it, block)):
            yield [(i, [(c, k)], x) for i, (c, k, x) in enumerate(batch)]
        return
    from verimath.openr1 import _boxed_label, _choice_value_key, _choices

    h = sha256()
    n = 0
    batch = []
    with (D / "dev9.jsonl").open("rb") as f:
        for row in f:
            h.update(row)
            i, j, c, k, problem, t, gens, _rr = json.loads(row)
            n += 1
            assert c == (_choices(problem, k) if t == "MCQ" else None)
            mapping = _choice_value_key(problem, k) if t == "MCQ" and c is None else None
            for g, x in enumerate(gens):
                alt = mapping if mapping and _boxed_label(x) else None
                batch.append(((i, j, g), [(c, k), alt or (c, k)], x))
                if len(batch) >= block:
                    yield batch
                    batch = []
        if batch:
            yield batch
    assert n == 217148 and h.hexdigest() == DEV


def child(dest, stage, rounds, full, block):
    Verifier, native, proc = load(stage)
    path = ROOT / "measurements" / dest / stage
    path.mkdir()
    modes = list(OUTPUT) if full else ["standard"]
    classes = {m: {} for m in modes}
    accum = {m: [Counter() for _ in range(rounds)] for m in modes}
    digests = [sha256() for _ in modes]
    print(native, flush=True)
    ns = time.perf_counter_ns
    gc.collect()
    gc.disable()
    total = 0
    with ExitStack() as files, (path / "blocks.jsonl").open("w") as log:
        streams = {
            m: [files.enter_context((path / f"{m}-{i}.ns").open("wb")) for i in range(rounds)]
            for m in modes
        }
        for idx, batch in enumerate(inputs(full, block)):
            total += len(batch)
            cases = [[] for _ in modes]
            for label, route, x in batch:
                for j, (c, k) in enumerate(route):
                    by_choice = classes[modes[j]]
                    if c not in by_choice:
                        by_choice[c] = [
                            Verifier(completion=True, choices=c, workers=1).verify
                            for _ in range(rounds + 1)
                        ]
                    funcs = by_choice[c]
                    r = funcs[-1](k, x)
                    digests[j].update(pack((*label, *payload(r))) if full else pack(payload(r)))
                    cases[j].append((funcs, k, x))
            print(idx, len(batch), flush=True)
            blocklog = []
            for _ in range(len(modes) * rounds):
                j, r = map(int, input().split())
                m = modes[j]
                # Cache access and function lookup mirror the one-process sample benchmark.
                prepared = [(v[r], k, x) for v, k, x in cases[j]]
                elapsed = []
                cpu = time.process_time_ns()
                t = ns()
                for verify, k, x in prepared:
                    start = ns()
                    _result = verify(k, x)
                    elapsed.append(ns() - start)
                active = ns() - t
                cpu = time.process_time_ns() - cpu
                accum[m][r].update(cpu=cpu, active=active)
                a = array("Q", elapsed)
                a.tofile(streams[m][r])
                blocklog.append((j, r, sum(elapsed), active, cpu))
                print("ok", flush=True)
            print(json.dumps([idx, len(batch), blocklog]), file=log)
            del cases, prepared, batch
    digests = {k: v.hexdigest() for k, v in zip(modes, digests)}
    assert total == (440433 if full else 27553)
    if full:
        assert digests == OUTPUT, digests
    info = proc.memory_info()
    res = {}
    for m in modes:
        series = []
        for i, f in enumerate(streams[m]):
            data = array("Q")
            with open(f.name, "rb") as read:
                data.fromfile(read, total)
            record = summary(data)
            c = accum[m][i]
            record.update(cpu_s=c["cpu"] / 1e9, active_s=c["active"] / 1e9)
            series.append(record)
        res[m] = series
    (path / "report.json").write_text(
        json.dumps(
            {
                "sha256": native,
                "digests": digests,
                "peak_MiB": getattr(info, "peak_wset", info.rss) / 2**20,
                "rss_MiB": info.rss / 2**20,
                "results": res,
            },
            indent=2,
        )
    )
    print("done", flush=True)


def blocked(dest, full, rounds, stages, block=1024):
    """Pair the releases on every block. Each pass keeps its own FIFO in source order."""
    rng = random.Random(SEED)
    modes = list(OUTPUT) if full else ["standard"]
    path = ROOT / "measurements" / dest
    path.mkdir(exist_ok=False, parents=True)
    workers = {}
    SHA = {}
    total = 0
    try:
        for s in stages:
            p = subprocess.Popen(
                [
                    sys.executable,
                    "-B",
                    __file__,
                    "child",
                    dest,
                    s,
                    str(rounds),
                    str(int(full)),
                    str(block),
                ],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                text=True,
            )
            workers[s] = p
            SHA[s] = p.stdout.readline().strip()
            assert len(SHA[s]) == 64, s
        assert len(set(SHA.values())) == len(stages)
        psutil.cpu_percent()
        with (path / "blocks.jsonl").open("w") as log:
            idx = 0
            while total < (440433 if full else 27553):
                blocks = [p.stdout.readline().strip() for p in workers.values()]
                assert len(set(blocks)) == 1 and blocks[0], blocks
                i, size = map(int, blocks[0].split())
                assert i == idx and 1 <= size <= block
                total += size
                # Keep passes in order. Randomize mode order, then build order for every pair.
                orders = []
                for r in range(rounds):
                    for j in rng.sample(range(len(modes)), len(modes)):
                        seq = rng.sample(range(len(stages)), len(stages))
                        orders.append([j, *seq])
                        for si in seq:
                            p = workers[stages[si]]
                            print(j, r, file=p.stdin, flush=True)
                            assert p.stdout.readline().strip() == "ok"
                if idx % 10 == 0:
                    freq = psutil.cpu_freq()
                    print(dest, idx, total, flush=True)
                print(
                    json.dumps(
                        {
                            "block": i,
                            "n": size,
                            "orders": orders,
                            "load": psutil.cpu_percent(),
                            "available_MiB": psutil.virtual_memory().available // 2**20,
                            "MHz": freq.current if freq else None,
                            "unix_time": time.time(),
                        }
                    ),
                    file=log,
                    flush=True,
                )
                idx += 1
            for p in workers.values():
                assert p.stdout.readline().strip() == "done"
    finally:
        for p in workers.values():
            p.stdin.close()
        for p in workers.values():
            assert p.wait() == 0
    reports = {s: json.loads((path / s / "report.json").read_text()) for s in stages}
    assert all(r["digests"] == reports[stages[0]]["digests"] for r in reports.values())
    results = {}
    for m in modes:
        results[m] = {}
        for s in stages[1:]:
            ref, alt = (reports[v]["results"][m] for v in (stages[0], s))
            comparison = stats(
                list(zip(ref, alt)),
                ["per_s", "mean_us", "p50_us", "p95_us", "p99_us", "p999_us", "active_s", "cpu_s"],
            )
            results[m][s] = comparison
            print(
                m,
                s,
                *(
                    round(comparison[metric]["paired_percent"], 2)
                    for metric in ["per_s", "p50_us", "p99_us"]
                ),
            )
    meta = {
        "seed": SEED,
        "stages": stages,
        "block": block,
        "rounds": rounds,
        "n": total,
        "versions": SHA,
        "metrics": results,
        "MiB": {k: v["peak_MiB"] for k, v in reports.items()},
    }
    (path / "summary.json").write_text(json.dumps(meta, indent=2))


if __name__ == "__main__":
    action = sys.argv[1]
    if action == "child":
        child(sys.argv[2], sys.argv[3], int(sys.argv[4]), bool(int(sys.argv[5])), int(sys.argv[6]))
    elif action == "warm-worker":
        warm_worker(sys.argv[2])
    elif action == "compare":
        replay(sys.argv[2])
    elif sys.argv[2] in ("full", "sample"):
        blocked(action, sys.argv[2] == "full", int(sys.argv[3]), sys.argv[4:])
    else:
        warm(action, int(sys.argv[2]), *sys.argv[3:])
