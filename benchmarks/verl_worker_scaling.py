"""Time verified veRL rewards with local execution, one Ray actor and two Ray actors."""
import argparse
import asyncio
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
from statistics import median
from time import perf_counter_ns

import torch

from verl_rewards import SHARD_SHA256, TOKENIZER_SHA256, field_batch
from verl_cpu_smoke import grade, manager
from verl_workers import check_rewards, local_reward_loop


def summary(samples):
    return {"samples_ms": samples, "median_ms": median(samples), "p95_ms": sorted(samples)[19]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("tokenizer", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    torch.set_num_threads(1)
    tokenizer, _, data, scores = field_batch(args.shard, args.tokenizer)
    statuses = ["equivalent" if score else "not_equivalent" for score in scores]
    ends = data.batch["attention_mask"][:, 1:].sum(dim=1) - 1
    expected = torch.zeros_like(data.batch["responses"], dtype=torch.float)
    expected[torch.arange(len(scores)), ends] = torch.tensor(scores)
    report = {
        "packages": {k: version(k) for k in ("verimath", "verl", "ray", "torch", "tensordict", "transformers")},
        "platform": platform.platform(), "python": platform.python_version(), "processor": platform.processor(),
        "source_shard_sha256": SHARD_SHA256, "tokenizer_sha256": TOKENIZER_SHA256,
        "omp_num_threads": os.environ.get("OMP_NUM_THREADS"), "ray_cpus": 2,
        "responses": len(data), "matches": int(sum(scores)), "response_tokens": int(ends.sum()) + len(data),
        "results": {},
    }

    async def in_process():
        scorer = manager(tokenizer)
        samples = []
        for repeat in range(22):
            start = perf_counter_ns()
            tensor, details = await grade(scorer, data)
            elapsed = (perf_counter_ns() - start) / 1e6
            assert torch.equal(tensor, expected)
            assert [d["verimath_status"] for d in details] == statuses
            assert all(d["verimath_decided"] for d in details)
            if repeat:
                samples.append(elapsed)
        return summary(samples)

    report["results"]["in_process"] = asyncio.run(in_process())
    for count in (1, 2):
        start = perf_counter_ns()
        print(f"Starting a local Ray instance for {count} veRL reward worker(s).", flush=True)
        with local_reward_loop(tokenizer, count) as loop:
            first = loop.compute_rm_score(data)
            first_seconds = (perf_counter_ns() - start) / 1e9
            check_rewards(first, data, scores, statuses)
            print(f"First verified batch in {first_seconds:.2f} s. Timing 21 warm batches.", flush=True)
            samples = []
            for _ in range(21):
                start = perf_counter_ns()
                result = loop.compute_rm_score(data)
                samples.append((perf_counter_ns() - start) / 1e6)
                check_rewards(result, data, scores, statuses)
        report["results"][f"ray_workers_{count}"] = {**summary(samples), "first_batch_seconds": first_seconds}
    for mode, result in report["results"].items():
        print(f"{mode}: 24/24 agree, median {result['median_ms']:.1f} ms, p95 {result['p95_ms']:.1f} ms")
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
