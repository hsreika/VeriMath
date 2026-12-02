"""Compare one mixed veRL reward manager with explicit per-rubric routing on reviewed OpenR1 rows."""
import argparse
import asyncio
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import sys
from time import perf_counter

import torch

from mixed_rewards import records
from openr1_choices import SHARDS
from verl_rewards import TOKENIZER_SHA256, load_tokenizer

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples"))
from verl_cpu_smoke import batch, grade, manager


async def routed_grade(managers, data):
    outputs = await asyncio.gather(*(m.run_single(data[i:i + 1]) for i, m in enumerate(managers)))
    tensor = managers[0].assemble_rm_scores(data, [out["reward_score"] for out in outputs])
    return tensor, [out["reward_extra_info"] for out in outputs]


async def measure(shards, tokenizer_file, output):
    torch.set_num_threads(1)
    tokenizer = load_tokenizer(tokenizer_file)
    field = records(shards)
    fallback = "+reward.custom_reward_function.reward_kwargs.ungraded_score=0.25"
    mixed_manager = manager(tokenizer, "reward.custom_reward_function.name=compute_score_from_rubric", fallback)
    fixed_managers = {}
    blocks = []
    for start in range(0, len(field), 8):
        rows = field[start:start + 8]
        mixed_rows, fixed_rows, route = [], [], []
        for row in rows:
            settings = {k: row[k] for k in ("choices", "unit", "abs_tol", "answer_type") if k in row}
            policy = tuple(settings.items())
            if policy not in fixed_managers:
                overrides = [f"+reward.custom_reward_function.reward_kwargs.{k}={json.dumps(v)}"
                             for k, v in policy]
                fixed_managers[policy] = manager(tokenizer, fallback, *overrides)
            route.append(fixed_managers[policy])
            mixed_rows.append(({"expected": row["expected"], **settings}, row["actual"]))
            fixed_rows.append((row["expected"], row["actual"]))
        blocks.append((batch(tokenizer, mixed_rows), batch(tokenizer, fixed_rows), route))

    trials = {"routed": [], "mixed": []}
    reference = None
    for sweep in range(8):
        for mode in (("routed", "mixed") if sweep % 2 == 0 else ("mixed", "routed")):
            results = []
            start = perf_counter()
            for mixed, fixed, route in blocks:
                result = await (grade(mixed_manager, mixed) if mode == "mixed" else routed_grade(route, fixed))
                results.append(result)
            elapsed_ms = 1000 * (perf_counter() - start)
            decisions = []
            for (tensor, details), (mixed, _, _) in zip(results, blocks, strict=True):
                ends = mixed.batch["attention_mask"][:, 1:].sum(dim=1) - 1
                expected = torch.zeros_like(tensor)
                expected[torch.arange(len(details)), ends] = tensor.new_tensor([d["score"] for d in details])
                assert torch.equal(tensor, expected)
                decisions.extend((d["verimath_status"], d["verimath_decided"], d["score"]) for d in details)
            if reference is None:
                reference = decisions
            assert decisions == reference
            for row, (status, decided, score) in zip(field, decisions, strict=True):
                assert decided == (status in ("equivalent", "not_equivalent"))
                assert score == (float(row["label"]) if decided else 0.25), row["id"]
                if decided:
                    assert (status == "equivalent") == bool(row["label"]), row["id"]
            if sweep:
                trials[mode].append(elapsed_ms)
    report = {"rows": len(field), "rubrics": len(fixed_managers), "statuses": Counter(d[0] for d in reference),
              "ordered_result_sha256": sha256(json.dumps(reference).encode()).hexdigest(),
              "source_shard_sha256": SHARDS, "tokenizer_sha256": TOKENIZER_SHA256,
              "response_tokens": sum(int(data.batch["attention_mask"][:, 1:].sum()) for data, _, _ in blocks),
              "batch_size": 8, "torch_threads": torch.get_num_threads(), "python": platform.python_version(),
              "platform": platform.platform(), "packages": {k: version(k) for k in
              ("verimath", "verl", "torch", "transformers", "tensordict", "pyarrow")},
              "elapsed_ms": trials, "median_ms": {mode: median(times) for mode, times in trials.items()}}
    output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(f"{len(field)} replies, {len(fixed_managers)} rubrics, {report['response_tokens']} tokens")
    print(dict(report["statuses"]))
    for mode, ms in report["median_ms"].items():
        print(f"{mode}: {ms:.2f} ms for all replies, median of 7 sweeps")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("tokenizer", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    asyncio.run(measure(args.shards, args.tokenizer, args.output))
