"""Measure and independently validate batch review on two pinned OpenR1 shards."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import platform
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from jsonl import make_workload
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS


def review_saved(path):
    reasons = {}
    with path.open("rb") as stream:
        for physical, encoded in enumerate(stream, 1):
            row = json.loads(encoded)
            if row["line"] != physical:
                raise ValueError("line numbering changed")
            if "error" in row:
                label = {"error": row["error"]["code"]}
            else:
                verdict = row["result"]
                if verdict["status"] == "equivalent":
                    continue
                label = {k: verdict[k] for k in ("status", "side", "message")}
            key = tuple(label.items())
            if key not in reasons:
                reasons[key] = {**label, "count": 0, "lines": []}
            group = reasons[key]
            group["count"] += 1
            if len(group["lines"]) < 3:
                group["lines"].append(physical)
    return sorted(reasons.values(), key=lambda g: (-g["count"], g["lines"][0]))


def time_runs(commands, source, verdicts):
    samples = {name: [] for name in (*commands, "rc25_with_python_review")}
    reference = None
    review = None
    summary = None
    for iteration in range(22):
        order = list(commands)
        shift = iteration % len(order)
        for name in order[shift:] + order[:shift]:
            start = perf_counter_ns()
            with verdicts.open("wb") as out:
                result = subprocess.run([*commands[name], str(source)], stdout=out, stderr=subprocess.PIPE,
                                        timeout=120)
            emitted = perf_counter_ns()
            if name == "rc25_batch":
                expected = review_saved(verdicts)
                # Include producing the same pretty-printed JSON with the existing status counts.
                combined = {**json.loads(result.stderr), "review": expected}
                json.dumps(combined, indent=2)
                if iteration:
                    samples["rc25_with_python_review"].append(perf_counter_ns() - start)
                if review is None:
                    review = expected
                assert review == expected
            if iteration:
                samples[name].append(emitted - start)
            current = json.loads(result.stderr)
            if name == "rc26_review":
                assert current.pop("review") == review
            with verdicts.open("rb") as written:
                digest = hashlib.file_digest(written, "sha256").hexdigest()
            observation = (digest, result.returncode, current)
            if reference is None:
                reference = observation
                summary = current
            assert observation == reference, name
    assert summary["rows"] == 2048 and reference[1] == 2
    assert sum(g["count"] for g in review) == 2048 - summary["statuses"]["equivalent"]
    return review, summary, reference[0], samples


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    candidate = [sys.executable, "-Im", "verimath"]
    baseline = [str(args.baseline_python.absolute()), "-Im", "verimath"]
    for cmd, ver in ((candidate, "0.1.0-rc.26"), (baseline, "0.1.0-rc.25")):
        assert subprocess.check_output([*cmd, "--version"], text=True).strip() == f"verimath {ver}"
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        source = root / "answers.jsonl"
        with source.open("wb") as out:
            for index, shard in enumerate(args.shards):
                part = root / f"{index}.jsonl"
                make_workload(shard, part, 1024, index)
                with part.open("rb") as stream:
                    shutil.copyfileobj(stream, out)
        commands = {"rc25_batch": [*baseline, "batch", "--completion"],
                    "rc26_batch": [*candidate, "batch", "--completion"],
                    "rc26_review": [*candidate, "batch", "--completion", "--review"]}
        review, summary, digest, samples = time_runs(commands, source, root / "verdicts.jsonl")
        for group in review:
            # Follow the first example in every group through the public review workflow.
            n = group["lines"][0]
            proc = subprocess.run([*candidate, "explain", "--completion", "--line", str(n), str(source)],
                                  capture_output=True, timeout=30)
            assert not proc.stderr and proc.returncode == (1 if group["status"] == "not_equivalent" else 2)
            text = proc.stdout.decode("utf8")
            assert text.startswith(f"JSONL line {n} (id ")
            assert f"[{group['status']}] {group['message']}" in text
        with source.open("rb") as stream:
            source_sha = hashlib.file_digest(stream, "sha256").hexdigest()
    timing = {k: {"median_ms": median(v)/1e6, "p95_ms": sorted(v)[19]/1e6, "samples_ns": v}
              for k, v in samples.items()}
    sides = Counter()
    for g in review:
        if g.get("status") != "not_equivalent":
            sides[g.get("side") or "unspecified"] += g["count"]
    print(f"{summary['rows']} rows; {len(review)} reasons; {sum(g['count'] for g in review)} rows to review")
    print("Ungraded by side:", dict(sides))
    for name, t in timing.items():
        print(f"{name:23} median {t['median_ms']:.2f} ms   p95 {t['p95_ms']:.2f} ms")
    report = dict(dataset=DATASET, revision=REVISION, shard_sha256=SHARDS, input_sha256=source_sha,
                  verdicts_sha256=digest, platform=platform.platform(), python=platform.python_version(),
                  summary=summary, ungraded_by_side=sides, review=review, timing=timing)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
