"""Time complete file-to-file grading and check every emitted verdict."""
import json
import sys


def python_stream(path):
    """Reference pipeline for the generated, valid completion-mode workload."""
    from verimath import Verifier

    fields = ("status", "message", "side", "offset", "witness")
    graders, statuses = {}, {}
    total = 0
    with open(path, "rb") as stream:
        for total, line in enumerate(stream, 1):
            row = json.loads(line)
            labels = row.get("choices")
            if labels not in graders:
                graders[labels] = Verifier(completion=True, **({"choices": labels} if labels else {}))
            verdict = graders[labels].verify(row["expected"], row["actual"])
            result = {field: getattr(verdict, field) for field in fields}
            statuses[verdict.status] = statuses.get(verdict.status, 0) + 1
            output = {"line": total, "id": row["id"], "result": result}
            sys.stdout.buffer.write(json.dumps(output, ensure_ascii=False, separators=(",", ":")).encode() + b"\n")
            sys.stdout.buffer.flush()
    print(json.dumps(dict(rows=total, invalid_records=0, statuses=statuses)), file=sys.stderr)
    failures = {"resource_limit_exceeded", "timeout", "cancelled", "internal_execution_failure"}
    return 2 if failures.intersection(statuses) else 0


def make_workload(shard, path, count, shard_index=0, *, expected_sha256=None):
    import hashlib
    import pyarrow.parquet as pq
    from openr1_choices import SHARDS, choices_for

    digest = hashlib.sha256()
    with shard.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != (expected_sha256 or SHARDS[shard_index]):
        raise ValueError(f"unexpected contents for pinned OpenR1 all/train shard {shard_index}")
    rows = choices = 0
    columns = ["uuid", "problem", "answer", "question_type", "generations"]
    with pq.ParquetFile(shard) as table, path.open("wb") as stream:
        for batch in table.iter_batches(columns=columns, batch_size=64):
            for row in batch.to_pylist():
                record = dict(id=row["uuid"], expected=row["answer"], actual=row["generations"][0])
                labels = choices_for(row)
                if labels:
                    record["choices"] = labels
                    choices += 1
                stream.write(json.dumps(record, ensure_ascii=False, separators=(",", ":")).encode() + b"\n")
                rows += 1
                if rows == count:
                    return choices
    raise ValueError(f"requested {count} rows but found {rows}")


def measure():
    import argparse
    import hashlib
    from importlib.metadata import version
    from pathlib import Path
    import platform
    import statistics
    import subprocess
    import tempfile
    from time import perf_counter_ns
    from openr1 import DATASET, REVISION
    from openr1_choices import SHARDS

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--native", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--rows", type=int, default=1024)
    parser.add_argument("--repeats", type=int, default=21)
    args = parser.parse_args()
    if min(args.rows, args.repeats) < 1:
        parser.error("rows and repeats must be positive")
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory, "input.jsonl")
        output = Path(directory, "verdicts.jsonl")
        choices = make_workload(args.shard, source, args.rows)
        commands = [
            ("native", [str(args.native.resolve()), "batch", "--completion", str(source)]),
            ("wheel_cli", [sys.executable, "-m", "verimath", "batch", "--completion", str(source)]),
            ("python_stream", [sys.executable, __file__, "--python-stream", str(source)]),
        ]
        samples = {name: [] for name, _ in commands}
        reference = summary = None
        for iteration in range(args.repeats + 1):
            shift = iteration % len(commands)
            for name, command in commands[shift:] + commands[:shift]:
                with output.open("wb") as dest:
                    start = perf_counter_ns()
                    child = subprocess.run(command, stdout=dest, stderr=subprocess.PIPE, timeout=120)
                    elapsed = perf_counter_ns() - start
                current = json.loads(child.stderr)
                with output.open("rb") as stream:
                    rows = [json.loads(line) for line in stream]
                if reference is None:
                    reference = rows, current, child.returncode
                    summary = current
                if (rows, current, child.returncode) != reference:
                    mismatch = next(((a, b) for a, b in zip(reference[0], rows) if a != b), None)
                    raise RuntimeError(f"{name} gave a different result: {mismatch}; "
                                       f"summaries {reference[1:]} vs {(current, child.returncode)}")
                if len(rows) != args.rows or current["invalid_records"] or child.returncode not in (0, 2):
                    raise RuntimeError(f"incomplete grading by {name}")
                if iteration:
                    samples[name].append(elapsed)
        results = {}
        for name, times in samples.items():
            median = statistics.median(times)
            results[name] = dict(median_ms=median / 1e6, rows_per_second=args.rows * 1e9 / median,
                                 p95_ms=sorted(times)[(95 * len(times) + 99) // 100 - 1] / 1e6, samples_ns=times)
        with source.open("rb") as stream:
            digest = hashlib.sha256()
            for block in iter(lambda: stream.read(1024 * 1024), b""):
                digest.update(block)
        raw = dict(dataset=DATASET, revision=REVISION, split="all/train", shard=0, shard_sha256=SHARDS[0],
                   rows=args.rows, choice_rows=choices, input_bytes=source.stat().st_size, input_sha256=digest.hexdigest(),
                   output_sha256=hashlib.sha256(json.dumps(reference[0], sort_keys=True).encode()).hexdigest(),
                   summary=summary, exit_code=reference[2], results=results, python=sys.version.split()[0],
                   verimath=version("verimath"), pyarrow=version("pyarrow"), platform=platform.platform(),
                   rustc=subprocess.check_output(["rustc", "-V"], text=True).strip())
    args.output.write_text(json.dumps(raw, indent=2) + "\n", encoding="utf8")
    for name, result in results.items():
        print(f"{name:14} {result['median_ms']:7.2f} ms median   {result['rows_per_second']:9,.0f} rows/s")
    print(f"{args.rows} identical ordered verdicts per run, {args.repeats} timed runs per entry point.")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--python-stream"]:
        sys.exit(python_stream(sys.argv[2]))
    measure()
