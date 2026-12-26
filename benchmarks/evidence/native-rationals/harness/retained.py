"""Fresh-process memory under repeated preparation and retention (cache off)."""

from __future__ import annotations

import gc
import json
import random
import subprocess
import sys

from replay import ROOT, SEED, load, stats

SCHEDULE = {"fraction": ("271/130", 100000), "poly": ("(x+1)^16", 20000), "big": ("(2^240+1)/7", 45000)}


def child(stage, task):
    Verifier, native, proc = load(stage)
    key, n = SCHEDULE[task]
    v = Verifier(cache_size=0, workers=1)
    for _ in range(512):
        v.prepare(key)
    gc.collect()
    gc.disable()
    info = proc.memory_info()
    start = info.rss
    initial = getattr(info, "private", info.rss)
    values = [v.prepare(key) for _ in range(n)]
    info = proc.memory_info()
    assert values[0].compare(values[-1]).equivalent is True
    result = {
        "native": native,
        "n": n,
        "peak_MiB": getattr(info, "peak_wset", info.rss) / 2**20,
        "live_RSS_MiB": (info.rss - start) / 2**20,
        "live_private_MiB": (getattr(info, "private", info.rss) - initial) / 2**20,
        "start_MiB": start / 2**20,
    }
    print(json.dumps(result))


def main(name, stages, cycles):
    dest = ROOT / "measurements" / name
    dest.mkdir(exist_ok=False, parents=True)
    rng = random.Random(SEED)
    results = {key: [] for key in SCHEDULE}
    with (dest / "pairs.jsonl").open("w") as log:
        for i in range(cycles):
            for task in rng.sample(list(SCHEDULE), len(SCHEDULE)):
                measurements = {}
                for stage in rng.sample(stages, len(stages)):
                    record = subprocess.check_output(
                        [sys.executable, "-B", __file__, "child", stage, task]
                    )
                    measurements[stage] = json.loads(record)
                results[task].append(measurements)
                print(json.dumps({"i": i, "case": task, "measures": measurements}), file=log, flush=True)
            print(i, flush=True)
    summary = {}
    for k, series in results.items():
        summary[k] = {
            s: stats(
                [[p[stages[0]], p[s]] for p in series], ["peak_MiB", "live_RSS_MiB", "live_private_MiB"]
            )
            for s in stages[1:]
        }
    (dest / "summary.json").write_text(
        json.dumps(
            {"stages": stages, "seed": SEED, "cycles": cycles, "cases": SCHEDULE, "metrics": summary},
            indent=2,
        )
    )


if __name__ == "__main__":
    if sys.argv[1] == "child":
        child(sys.argv[2], sys.argv[3])
    else:
        main(sys.argv[1], sys.argv[3:], int(sys.argv[2]))
