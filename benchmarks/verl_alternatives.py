"""Compare single and multiple answer keys through veRL's CPU reward manager."""
import argparse
import asyncio
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import sys
from time import perf_counter_ns

import torch
from transformers import ByT5Tokenizer

from accepted_answers import BOX_ID, DROP_SHA, box_responses, numeric_rows
from openr1_integers import SHARD_SHA256

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples"))
from verl_cpu_smoke import batch, grade, manager


async def checked_scores(scorer, data, expected):
    start = perf_counter_ns()
    tensor, details = await grade(scorer, data)
    elapsed = (perf_counter_ns() - start) / 1e6
    # Verify that rewards occupy only the final non-padding token.
    scores = [s for s, _ in expected]
    ends = data.batch["attention_mask"][:, 1:].sum(dim=1) - 1
    assert tensor[torch.arange(len(scores)), ends].tolist() == scores
    assert tensor.count_nonzero().item() == sum(scores)
    assert [(d["score"], d["verimath_reference_index"]) for d in details] == expected
    assert all(d["verimath_decided"] and d["verimath_status"] ==
               ("equivalent" if s else "not_equivalent") for d, s in zip(details, scores, strict=True))
    return elapsed


async def measure(args):
    torch.set_num_threads(1)
    tokenizer = ByT5Tokenizer(clean_up_tokenization_spaces=False)
    scorer = manager(tokenizer, "reward.custom_reward_function.name=compute_score_from_rubric",
                     "+reward.custom_reward_function.reward_kwargs.include_reference_index=true")
    areas, responses = box_responses(args.shard)
    geometry = {}
    for keys, label, expected in [(str(areas[0]), "primary", [(1, 1), (0, 1)]),
                                  (list(map(str, areas)), "accepted", [(1, 1), (1, 2)])]:
        data = batch(tokenizer, [({"expected": keys, "unit": "cm²"}, response) for response in responses])
        await checked_scores(scorer, data, expected)
        geometry[label] = expected
        print(f"OpenR1 {label} (reward, reference index): {expected}", flush=True)

    rows, total = numeric_rows(args.drop)
    modes = ("primary", "earlier_annotations")
    counts = {m: Counter() for m in modes}
    positions = {m: Counter() for m in modes}
    timing = {m: [] for m in modes}
    # Every 23rd eligible row in source order for the timed subset.
    timed = {}
    for mode in modes:
        items, oracle = [], []
        for _, _, annotations in rows:
            keys, actual = annotations[:-1], annotations[-1]
            if mode == "primary":
                keys = keys[:1]
            value = Fraction(actual)
            hit = next((i for i, key in enumerate(keys, 1) if Fraction(key) == value), None)
            expected = (int(hit is not None), hit or 1)
            oracle.append(expected)
            counts[mode]["matches" if hit else "differences"] += 1
            if hit:
                positions[mode][hit] += 1
            items.append(({"expected": keys[0] if mode == "primary" else keys}, actual))
        for i in range(0, len(items), 128):
            await checked_scores(scorer, batch(tokenizer, items[i:i + 128]), oracle[i:i + 128])
        timed[mode] = (batch(tokenizer, items[::23]), oracle[::23])
        print(f"DROP {mode}: {counts[mode]['matches']} matches, {counts[mode]['differences']} differences", flush=True)
    for trial in range(10):
        for mode in (modes if trial % 2 == 0 else modes[::-1]):
            ms = await checked_scores(scorer, *timed[mode])
            if trial:
                timing[mode].append(round(ms, 3))
    medians = {m: median(timing[m]) for m in modes}
    sample_size = len(timed["primary"][1])
    print(f"Median ms per {sample_size} held-out answers: {medians}", flush=True)
    report = {
        "python": platform.python_version(), "platform": platform.platform(), "processor": platform.processor(),
        "packages": {p: version(p) for p in ("verimath", "verl", "torch", "transformers")},
        "openr1": {"uuid": BOX_ID, "shard_sha256": SHARD_SHA256, "areas_cm2": areas,
                   "response_sha256": [sha256(r.encode()).hexdigest() for r in responses], "scores_and_keys": geometry},
        "drop": {"sha256": DROP_SHA, "total_questions": total, "numeric_questions": len(rows),
                 "counts": counts, "matches_by_reference": positions, "timed_questions": sample_size,
                 "milliseconds": timing, "median_ms": medians},
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("drop", type=Path)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    asyncio.run(measure(parser.parse_args()))
