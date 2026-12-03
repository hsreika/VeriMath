"""Compare final-line grading of complete answers and deliberately unfinished fenced examples."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
from time import perf_counter_ns

import pyarrow.parquet as pq

from gsm8k import load_data, payload
from metric_area import PINS


def encode(rows):
    return b"".join((json.dumps(row, ensure_ascii=False) + "\n").encode() for row in rows)


def grade(binary, data):
    start = perf_counter_ns()
    run = subprocess.run([binary, "batch", "--final-line"], input=data, capture_output=True, timeout=120)
    elapsed = perf_counter_ns() - start
    if run.returncode not in (0, 2):
        raise RuntimeError(run.stderr.decode(errors="replace"))
    summary = json.loads(run.stderr)
    assert summary["invalid_records"] == 0 and summary["rows"] == data.count(b"\n")
    return run.stdout, elapsed


def records(output, rows):
    graded = [json.loads(line) for line in output.splitlines()]
    assert [r["id"] for r in graded] == [r["id"] for r in rows]
    return [r["result"] for r in graded]


def field(paths, binaries):
    counts = Counter()
    verdict_hash = hashlib.sha256()
    for (shard, digest), path in zip(PINS.items(), paths, strict=True):
        with path.open("rb") as source:
            assert hashlib.file_digest(source, "sha256").hexdigest() == digest
        for batch in pq.ParquetFile(path).iter_batches(batch_size=128, columns=["uuid", "answer", "generations"]):
            rows = []
            for item in batch.to_pylist():
                for i, text in enumerate(item["generations"]):
                    rows.append(dict(id=f"{shard}/{item['uuid']}/{i}", expected=item["answer"], actual=text))
            data = encode(rows)
            (old, _), (new, _) = [grade(exe, data) for exe in binaries]
            assert old == new, "a verdict on the original OpenR1 responses changed"
            verdict_hash.update(new)
            counts.update(r["status"] for r in records(new, rows))
    return dict(counts=dict(counts), verdict_sha256=verdict_hash.hexdigest())


def controls(directory):
    rows = []
    truths = []
    selected = []
    for index, (key, text, _, truth) in enumerate(load_data(directory)):
        if truth is None:
            continue
        working = text.rstrip().rpartition("\n")[0]
        # The fixture supplies all fences and final-line declarations in a control.
        if any(marker in working.lower() for marker in ("final answer:", "~~~", chr(96) * 3, "<think>")):
            continue
        line = "Final answer: " + payload(text)
        fence = "~~~~" if index % 2 else chr(96) * 3
        intro = f"{working}\nExample output only:\n{fence}text\n"
        for name, actual in (("plain", working + "\n" + line), ("open", intro + line),
                             ("closed", intro + "n + 1\n" + fence + "\n" + line)):
            rows.append(dict(id=f"{index}/{name}", expected=payload(key), actual=actual))
            truths.append((name, "equivalent" if truth else "not_equivalent"))
            if index % 17 == 0:
                selected.append(rows[-1])
    return rows, truths, selected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("gsm8k", type=Path)
    parser.add_argument("shards", nargs=3, type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    binaries = [p.resolve() for p in (args.baseline, args.candidate)]
    report = dict(versions=[subprocess.check_output([exe, "--version"], text=True).strip() for exe in binaries],
                  python=platform.python_version(), platform=platform.platform(), openr1=field(args.shards, binaries))
    print("Original OpenR1 verdicts and diagnostics agree:", report["openr1"]["counts"], flush=True)
    rows, truths, selected = controls(args.gsm8k)
    data = encode(rows)
    report["controls"] = {}
    for name, exe in zip(("baseline", "candidate"), binaries, strict=True):
        results, _ = grade(exe, data)
        counts = {group: Counter() for group in ("plain", "open", "closed")}
        for row, result, (group, truth) in zip(rows, records(results, rows), truths, strict=True):
            expected = "inconclusive" if name == "candidate" and group == "open" else truth
            assert result["status"] == expected, (row["id"], result, expected)
            if expected == "inconclusive":
                marker = row["actual"].encode().index(b"Example output only:\n") + len(b"Example output only:\n")
                assert result["side"] == "actual" and result["offset"] == marker
            counts[group][result["status"]] += 1
        report["controls"][name] = counts
        print(name, {k: dict(v) for k, v in counts.items()}, flush=True)
    data = encode(selected)
    samples = [[], []]
    warm_outputs = {}
    for trial in range(12):
        for n in ((0, 1) if trial % 2 == 0 else (1, 0)):
            output, ns = grade(binaries[n], data)
            if trial:
                assert output == warm_outputs[n]
                samples[n].append(ns)
            else:
                warm_outputs[n] = output
    report.update(timed_rows=len(selected), timed_input_sha256=hashlib.sha256(data).hexdigest(), sweep_ns=samples)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(len(selected), "timed rows, median ms:", [round(median(s)/1e6, 3) for s in samples])


if __name__ == "__main__":
    main()
