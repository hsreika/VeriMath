"""Compare decoded callbacks and veRL CPU reward tensors on 24 reviewed OpenR1 answers."""
import argparse
import asyncio
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import sys
from time import perf_counter_ns

import torch
from transformers import PreTrainedTokenizerFast

from openr1_integers import HERE, SHARD_SHA256, reviewed_predictions

sys.path.insert(0, str(HERE.parent / "examples"))
from verl_cpu_smoke import batch, grade, manager


TOKENIZER_SHA256 = "8414cab924d8b9b33013f0d221c5862f365ee9be39c5c2bfae8a5a9e970478a6"


def load_tokenizer(tokenizer_file):
    if sha256(tokenizer_file.read_bytes()).hexdigest() != TOKENIZER_SHA256:
        raise ValueError("unexpected GPT-2 tokenizer file")
    return PreTrainedTokenizerFast(tokenizer_file=str(tokenizer_file), pad_token="<|endoftext|>",
                                   clean_up_tokenization_spaces=False)


def field_batch(shard, tokenizer_file):
    tokenizer = load_tokenizer(tokenizer_file)
    reviewed = reviewed_predictions(shard)
    rows = [(key, answer) for _, key, answer, _ in reviewed]
    expected = [float(match) for _, _, _, match in reviewed]
    data = batch(tokenizer, rows)
    return tokenizer, rows, data, expected


async def measure(shard, tokenizer_file, output):
    torch.set_num_threads(1)
    tokenizer, rows, data, expected = field_batch(shard, tokenizer_file)
    scorer = manager(tokenizer)
    print(f"Replaying {len(rows)} reviewed completions with {type(scorer).__name__}.", flush=True)
    timings = {"decoded_callback": [], "reward_manager": []}
    ends = data.batch["attention_mask"][:, 1:].sum(dim=1) - 1

    for trial in range(8):
        for name in (reversed(timings) if trial % 2 else timings):
            start = perf_counter_ns()
            if name == "reward_manager":
                tensor, details = await grade(scorer, data)
            else:
                details = [scorer.compute_score("math", answer, key) for key, answer in rows]
            elapsed = (perf_counter_ns() - start) / 1e6
            if name == "reward_manager":
                assert tensor[range(len(rows)), ends].tolist() == expected
                assert tensor.count_nonzero().item() == sum(expected)
            assert [r["score"] for r in details] == expected
            assert all(r["verimath_decided"] for r in details)
            if trial:
                timings[name].append(round(elapsed, 3))

    report = {"packages": {k: version(k) for k in ("verimath", "verl", "torch", "transformers", "tensordict")},
              "platform": platform.platform(), "python": platform.python_version(),
              "tokenizer_sha256": TOKENIZER_SHA256, "torch_threads": torch.get_num_threads(),
              "source_shard_sha256": SHARD_SHA256, "reviewed_matches": int(sum(expected)),
              "reviewed_mismatches": len(expected) - int(sum(expected)),
              "response_tokens": int(data.batch["attention_mask"][:, 1:].sum()),
              "results": {name: {"times_ms": values, "median_ms": median(values)}
                          for name, values in timings.items()}}
    output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    for name, result in report["results"].items():
        print(f"{name}: 24/24 agreed with review; median {result['median_ms']:.3f} ms per batch")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("tokenizer", type=Path, help="pinned GPT-2 tokenizer.json")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    asyncio.run(measure(args.shard, args.tokenizer, args.output))
