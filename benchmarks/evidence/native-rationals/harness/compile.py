"""Randomized fresh target builds. Keep the dependency and OS file caches hot."""

import json
import random
import subprocess
import sys
import time

import psutil
from replay import ROOT, SEED, stats


def main(dest, cycles, stages):
    rng = random.Random(SEED)
    path = ROOT / "measurements" / dest
    path.mkdir(parents=True)
    sources = {s: ROOT / ("baseline" if s == "old" else "versions/" + s) for s in stages}
    records = {s: json.loads((ROOT / "builds" / s / "build.json").read_bytes()) for s in stages}
    pairs = []
    psutil.cpu_percent()
    with (path / "pairs.jsonl").open("w") as log:
        for i in range(cycles):
            order = rng.sample(stages, len(stages))
            pair = {}
            for k in order:
                label = f"{dest}-{i}-{k}"
                subprocess.run(
                    [sys.executable, "-B", ROOT / "build.py", sources[k], label],
                    check=True,
                    stdout=subprocess.DEVNULL,
                )
                record = json.loads((ROOT / "builds" / label / "build.json").read_bytes())
                assert record["cold"]
                for key in ("source_digest", "lock", "rustflags", "flags", "rustc", "python", "adapter"):
                    assert records[k][key] == record[key], (k, key)
                pair[k] = {
                    "build_s": record["build_s"],
                    "time": time.time(),
                    "load": psutil.cpu_percent(),
                    "available_MiB": psutil.virtual_memory().available / 2**20,
                }
                for binary in ("_native.dll", "verimath.exe"):
                    pair[k][binary] = record[binary]
                    if record[binary] != records[k][binary]:
                        raise ValueError(f"Fresh {k} build changed {binary} in trial {i}")
                print(i, k, round(record["build_s"], 2), flush=True)
            pairs.append(pair)
            print(json.dumps(pair), file=log, flush=True)
    comparison = stats([(p[stages[0]], p[stages[1]]) for p in pairs], ["build_s"])
    digests = {
        s: {
            file: sorted({p[s][file]["sha256"] for p in pairs})
            for file in ["_native.dll", "verimath.exe"]
        }
        for s in stages
    }
    (path / "summary.json").write_text(
        json.dumps(
            {"seed": SEED, "stages": stages, "n": cycles, "digests": digests, "metrics": comparison},
            indent=2,
        )
    )
    print(comparison, flush=True)


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]), sys.argv[3:])
