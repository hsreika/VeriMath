"""A second estimate over paired blocks, retaining all prompts and every round.

Aggregate verification durations by contiguous blocks before resampling. This
checks whether the result survives changes in the mix of prompts and their
local timing conditions. It does not turn repeated calls into independent data.
"""

from __future__ import annotations

import json
import random
import sys
from collections import Counter
from pathlib import Path
from statistics import median

import psutil

SEED = 20261226


def lines(path):
    return [json.loads(line) for line in path.read_bytes().splitlines()]


def paired_blocks(root):
    data = json.loads((root / "summary.json").read_bytes())
    old, new = data["stages"]
    count = data["rounds"]
    entries = lines(root / "blocks.jsonl")
    records = {s: lines(root / s / "blocks.jsonl") for s in (old, new)}
    assert len(entries) == len(records[old]) == len(records[new])
    out = {}
    modes = list(data["metrics"])
    expected = ["standard", "mapped"] if data["n"] == 440433 else ["standard"]
    assert modes == expected and sum(entry["n"] for entry in entries) == data["n"]
    for m, mode in enumerate(modes):
        totals = []
        order_totals = [Counter(), Counter()]
        for i, entry in enumerate(entries):
            assert entry["block"] == i
            costs = []
            for stage in (old, new):
                idx, n, inner = records[stage][i]
                assert idx == i and n == entry["n"] and len(inner) == len(modes) * count
                assert [k for j, k, *_ in inner if j == m] == list(range(count))
                times = [elapsed for j, _, elapsed, _, _ in inner if j == m]
                costs.append(times)
            orders = [a for j, a, b in entry["orders"] if j == m and {a, b} == {0, 1}]
            assert len(orders) == count
            for k, first in enumerate(orders):
                order_totals[first].update(a=costs[0][k], b=costs[1][k], n=1)
            totals.append(tuple(sum(x) for x in costs))
        rng = random.Random(SEED)
        n = len(totals)
        width = round(n ** (1 / 3))

        # Percent change in throughput for the same number of operations.
        def delta(values):
            a, b = zip(*values)
            return 100 * (sum(a) / sum(b) - 1)

        estimates = []
        for _ in range(6000):
            starts = rng.choices(range(n), k=(n + width - 1) // width)
            sample = [totals[(i + j) % n] for i in starts for j in range(width)][:n]
            estimates.append(delta(sample))
        estimates.sort()
        out[mode] = {
            "n_blocks": n,
            "width_blocks": width,
            "throughput_delta_pct": delta(totals),
            "interval": [estimates[150], estimates[5849]],
            "by_first_build": {
                s: {"n": r["n"], "throughput_delta_pct": 100 * (r["a"] / r["b"] - 1)}
                for s, r in zip([old, new], order_totals)
            },
            "chronological_quarters_pct": [
                delta(totals[n * i // 4 : n * (i + 1) // 4]) for i in range(4)
            ],
            "positive_blocks": sum(a > b for a, b in totals),
            "median_load_pct": median(r["load"] for r in entries),
        }
    (root / "robustness.json").write_text(json.dumps(out, indent=2))
    print(json.dumps(out))


if __name__ == "__main__":
    psutil.Process().cpu_affinity([0])
    paired_blocks(Path(sys.argv[1]))
