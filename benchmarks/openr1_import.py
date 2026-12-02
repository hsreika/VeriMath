"""Compare the installed OpenR1 importer to the RC26 benchmark preparation on pinned shards."""
import argparse
from collections import Counter
from contextlib import ExitStack
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import pyarrow.parquet as pq
from verimath import Verifier

from jsonl import make_workload
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS, choices_for, terminal_label

IMPORT = [sys.executable, "-Im", "verimath.openr1"]
GRADE = [sys.executable, "-Im", "verimath", "batch"]


def grade(command, source, output):
    with output.open("wb") as out:
        child = subprocess.run([*command, str(source)], stdout=out, stderr=subprocess.PIPE, timeout=180)
    if child.returncode not in (0, 2):
        raise RuntimeError(child.stderr.decode())
    summary = json.loads(child.stderr)
    assert summary["invalid_records"] == 0
    return summary


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def compare(shard, index, baseline, work):
    old, new, before, after = [work / name for name in ("old", "new", "before", "after")]
    with pq.ParquetFile(shard) as table:
        count = table.metadata.num_rows
    make_workload(shard, old, count, index)  # Also checks the pinned shard digest.
    subprocess.run([*IMPORT, str(shard), "-o", str(new)], check=True)
    old_summary = grade(baseline, old, before)
    new_summary = grade(GRADE, new, after)
    assert count == old_summary["rows"] == new_summary["rows"]
    added, checks, routes = Counter(), Counter(), Counter()
    examples, graders = [], {}
    columns = ["uuid", "problem", "answer", "question_type", "generations"]
    with ExitStack() as stack:
        table = stack.enter_context(pq.ParquetFile(shard))
        batches = table.iter_batches(batch_size=32, columns=columns)
        raw = (row for batch in batches for row in batch.to_pylist())
        streams = [map(json.loads, stack.enter_context(f.open("rb"))) for f in (old, new, before, after)]
        for line, (row, initial, final, was, now) in enumerate(zip(raw, *streams, strict=True), 1):
            assert was.get("id") == now.get("id") == initial["id"] == final["id"] == row["uuid"]
            assert initial["actual"] == final["actual"] == row["generations"][0]
            assert initial["expected"] == final["expected"] == row["answer"]
            assert final["completion"] is True and final["generation"] == 0
            assert was["line"] == now["line"] == line
            prev, labels = initial.get("choices"), final.get("choices")
            routes[f"{prev or 'math'} to {labels or 'math'}"] += 1
            if prev == labels:
                assert was == now
                continue
            assert prev is None and labels and was["result"]["side"] == "expected"
            assert was["result"]["status"] not in ("equivalent", "not_equivalent")
            key = re.sub(r"[^A-Z]", "", row["answer"])
            assert choices_for({**row, "answer": key}) == labels
            status = now["result"]["status"]
            added[status] += 1
            submitted = terminal_label(final["actual"], labels)
            if status not in ("equivalent", "not_equivalent"):
                checks["abstained_with_readable_label" if submitted else "abstained_without_label"] += 1
                continue
            assert submitted and (key == submitted) == (status == "equivalent")
            checks["agreements_with_label_reader"] += 1
            if labels not in graders:
                graders[labels] = Verifier(choices=labels, completion=True)
            wrong_key = labels[(labels.index(submitted) + 1) % len(labels)]
            assert graders[labels].verify(wrong_key, final["actual"]).equivalent is False
            checks["rejected_rotated_keys"] += 1
            if status == "not_equivalent" or not examples:
                examples.append(dict(line=line, id=row["uuid"], key=key, submitted=submitted))
    return dict(shard=index, sha256=SHARDS[index], rows=count, routes=routes, new_routes=added,
                checks=checks, examples=examples, baseline=old_summary, current=new_summary,
                jsonl_sha256=digest(new), verdicts_sha256=digest(after))


def timings(shard, work):
    n = 1024
    source, out = work / "timed.jsonl", work / "verdicts.jsonl"
    samples = {"import": [], "batch": [], "total": []}
    reference = None
    for i in range(12):
        start = perf_counter_ns()
        subprocess.run([*IMPORT, str(shard), "--limit", str(n), "-o", str(source)], check=True)
        imported = perf_counter_ns()
        summary = grade(GRADE, source, out)
        done = perf_counter_ns()
        assert summary["rows"] == n
        observation = (digest(source), digest(out), summary)
        if reference is None:
            reference = observation
        assert reference == observation
        if i:
            for k, value in zip(samples, (imported - start, done - imported, done - start), strict=True):
                samples[k].append(value)
    return dict(rows=n, warmups=1, repeats=11, jsonl_sha256=reference[0], verdicts_sha256=reference[1],
                input_bytes=source.stat().st_size, summary=summary,
                stages={k: dict(median_ms=median(s) / 1e6, p95_ms=sorted(s)[-1] / 1e6,
                                rows_per_second=n * 1e9 / median(s), samples_ns=s) for k, s in samples.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    baseline = [str(args.baseline_python.resolve()), "-Im", "verimath"]
    assert subprocess.check_output([*baseline, "--version"], text=True).strip() == "verimath 0.1.0-rc.26"
    assert version("verimath") == "0.1.0rc27"
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        shards = [compare(path, i, [*baseline, "batch", "--completion"], work) for i, path in enumerate(args.shards)]
        times = timings(args.shards[0], work)
    report = dict(dataset=DATASET, revision=REVISION, split="all/train", generation=0, baseline="0.1.0rc26",
                  version=version("verimath"), python=platform.python_version(), platform=platform.platform(),
                  pyarrow=version("pyarrow"), shards=shards, timing=times)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    for s in shards:
        print(f"Shard {s['shard']}  {s['rows']:,} original rows  {dict(s['new_routes'])}")
    for name, stage in times["stages"].items():
        print(f"{name:7} {stage['median_ms']:7.2f} ms median   {stage['p95_ms']:7.2f} ms p95   "
              f"{stage['rows_per_second']:,.0f} rows/s")


if __name__ == "__main__":
    main()
