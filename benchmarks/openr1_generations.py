"""Replay all OpenR1 responses and time one-pass vs indexed exports on identical questions."""
import argparse
from collections import Counter
from contextlib import ExitStack
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import pyarrow as pa
import pyarrow.parquet as pq

from metric_area import PINS
from openr1_import import digest, grade


def export(python, shard, output, *selection):
    subprocess.run([python, "-Im", "verimath.openr1", shard, *selection, "-o", output], check=True)


def source_rows(shard):
    with pq.ParquetFile(shard) as table:
        for batch in table.iter_batches(batch_size=32, columns=["uuid", "answer", "generations"]):
            yield from batch.to_pylist()


def replay(shard, baseline, work):
    first, every = work / "first.jsonl", work / "every.jsonl"
    export(baseline, shard, first)
    export(sys.executable, shard, every, "--all-generations")
    first_grades, all_grades = work / "first-grades.jsonl", work / "all-grades.jsonl"
    grade([baseline, "-Im", "verimath", "batch"], first, first_grades)
    grade([sys.executable, "-Im", "verimath", "batch"], every, all_grades)
    counts, generations = Counter(), Counter()
    all_lines = questions = later_match = lost_match = 0
    example = None
    with ExitStack() as files:
        def reader(path):
            return map(json.loads, files.enter_context(path.open("rb")))
        old, new, prior, graded = map(reader, (first, every, first_grades, all_grades))
        for index, source in enumerate(source_rows(shard)):
            questions += 1
            expected, first_verdict = next(old), next(prior)
            generations[len(source["generations"])] += 1
            assert source["generations"] and first_verdict["line"] == index + 1
            outcomes = []
            for gen, text in enumerate(source["generations"]):
                row, verdict = next(new), next(graded)
                all_lines += 1
                assert row.pop("source_row") == index and row["generation"] == gen
                assert row == {**expected, "generation": gen, "actual": text}
                assert row["id"] == source["uuid"] == verdict.get("id")
                assert row["expected"] == source["answer"] and row["actual"] == text
                assert verdict["line"] == all_lines
                if gen == 0:
                    assert row == expected and verdict["result"] == first_verdict["result"]
                status = verdict["result"]["status"]
                counts[status] += 1
                outcomes.append(status)
            if outcomes[0] != "equivalent" and "equivalent" in outcomes[1:]:
                later_match += 1
                if example is None:
                    example = dict(source_row=index, id=source["uuid"], statuses=outcomes)
            if outcomes[0] == "equivalent" and any(s != "equivalent" for s in outcomes[1:]):
                lost_match += 1
        assert all(next(rows, None) is None for rows in (old, new, prior, graded))
    return dict(questions=questions, responses=all_lines, counts_by_status=counts,
                questions_by_generation_count=generations, first_not_match_then_match=later_match,
                first_match_then_nonmatch_or_ungraded=lost_match, example=example,
                export_sha256=digest(every), verdict_sha256=digest(all_grades))


def paired_timing(shard, baseline, work):
    # Two indexed exports can cover this subset completely with no special handling.
    with pq.ParquetFile(shard) as table:
        pairs = (row for batch in table.iter_batches(batch_size=32) for row in batch.to_pylist()
                 if len(row["generations"]) == 2)
        corpus = pa.Table.from_pylist(list(islice(pairs, 512)), schema=table.schema_arrow)
    assert len(corpus) == 512
    fixture = work / "two.parquet"
    pq.write_table(corpus, fixture)
    paths = [work / name for name in ("zero.jsonl", "one.jsonl", "all.jsonl")]
    times = {"two_indexed": [], "one_pass": []}
    for trial in range(8):
        for mode in (list(times) if trial % 2 == 0 else list(reversed(times))):
            start = perf_counter_ns()
            if mode == "two_indexed":
                for pos, path in enumerate(paths[:2]):
                    export(baseline, fixture, path, "--generation", str(pos))
            else:
                export(sys.executable, fixture, paths[2], "--all-generations")
            if trial:
                times[mode].append(perf_counter_ns() - start)
        with ExitStack() as files:
            zero, one, all_rows = (map(json.loads, files.enter_context(p.open("rb"))) for p in paths)
            for i, pair in enumerate(zip(zero, one, strict=True)):
                for item in pair:
                    assert next(all_rows) == {**item, "source_row": i}
            assert i == 511 and next(all_rows, None) is None
    return dict(questions=512, responses=1024, input_sha256=digest(fixture), times_ns=times,
                median_ms={mode: round(median(values)/1e6, 3) for mode, values in times.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=3, type=Path, help="pinned shards 0, 1 and 19 in order")
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    baseline = args.baseline_python.resolve()
    baseline_version = subprocess.check_output([baseline, "-Ic",
        "from importlib.metadata import version; print(version('verimath'), version('pyarrow'))"], text=True).strip()
    result = dict(baseline_verimath_pyarrow=baseline_version, candidate=version("verimath"),
                  pyarrow=pa.__version__, python=platform.python_version(), platform=platform.platform(), shards={})
    with TemporaryDirectory() as folder:
        work = Path(folder)
        for path, (n, pin) in zip(args.shards, PINS.items(), strict=True):
            assert digest(path) == pin
            report = replay(path, baseline, work)
            result["shards"][n] = dict(input_sha256=pin, **report)
            print(f"Shard {n}: {report['questions']} questions, {report['responses']} responses, "
                  f"{report['first_not_match_then_match']} first matched on a later response.", flush=True)
        result["timing"] = paired_timing(args.shards[0], baseline, work)
        print("Median export time for 1,024 responses (ms):", result["timing"]["median_ms"])
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
