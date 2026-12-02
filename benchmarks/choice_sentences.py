"""Replay complete OpenR1 responses and check every newly decided option against its submitted label."""
import argparse
from collections import Counter
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from markdown_answers import DECISIONS
from openr1_choices import terminal_label
from openr1_import import digest, grade


def compare(source, ref, commands, work):
    assert digest(source) == ref["input_sha256"]
    files = [work / "rc36.jsonl", work / "rc37.jsonl"]
    summaries = [grade(cmd, source, path) for cmd, path in zip(commands, files, strict=True)]
    transitions = Counter()
    reviewed = []
    negative_keys = []
    conflicting = []
    with source.open("rb") as rows, files[0].open("rb") as old, files[1].open("rb") as new:
        for line, (raw, a, b) in enumerate(zip(rows, old, new, strict=True), 1):
            if a == b:
                continue
            row, first, second = map(json.loads, (raw, a, b))
            assert first["line"] == second["line"] == line and first["id"] == second["id"] == row["id"]
            before, after = first["result"]["status"], second["result"]["status"]
            transitions[f"{before} -> {after}"] += 1
            entry = {"line": line, "before": before, "after": after}
            if after in DECISIONS:
                alphabet = row["choices"]
                key = terminal_label(row["expected"], alphabet)
                answer = terminal_label(row["actual"], alphabet)
                assert key and answer and before not in DECISIONS and ((key == answer) == (after == "equivalent"))
                entry.update(key=key, submitted=answer)
                other = alphabet[(alphabet.index(answer) + 1) % len(alphabet)]
                negative_keys.append(dict(row, expected=other))
                head, marker, final = row["actual"].partition("</think>")
                if not marker:
                    head, final = "", row["actual"]
                conflicting.append(dict(row, actual=f"{head}{marker}\nI checked. My final answer is {other}.\n{final}"))
            reviewed.append(entry)
    if negative_keys:
        controls = work / "other-keys.jsonl"
        for cases, status in ((negative_keys, "not_equivalent"), (conflicting, "inconclusive")):
            controls.write_bytes(b"".join(json.dumps(r).encode() + b"\n" for r in cases))
            checked = grade(commands[1], controls, work / "control-output.jsonl")
            assert checked["statuses"] == {status: len(cases)}
    return {"shard": ref["shard"], "input_sha256": ref["input_sha256"], "rows": summaries[0]["rows"],
            "output_sha256": [digest(path) for path in files], "summaries": summaries,
            "transitions": transitions, "different_key_controls": len(negative_keys),
            "conflicting_declaration_controls": len(conflicting), "changed": reviewed}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path, nargs=3, help="pinned generation-zero JSONL for shards 0, 1, 19")
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--candidate-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    pins = json.loads(Path(__file__).with_name("parallel-jsonl-results.json").read_bytes())
    interpreters = [str(path.resolve()) for path in (args.baseline_python, args.candidate_python)]
    versions = [subprocess.check_output([exe, "-Im", "verimath", "--version"], text=True).strip()
                for exe in interpreters]
    assert versions == ["verimath 0.1.0-rc.36", "verimath 0.1.0-rc.37"]
    commands = [[exe, "-Im", "verimath", "batch", "--workers", "4"] for exe in interpreters]
    runtime = [subprocess.check_output([exe, "--version"], text=True).strip() for exe in interpreters]
    assert runtime[0] == runtime[1]
    with TemporaryDirectory() as directory:
        work = Path(directory)
        field = [compare(src, pin, commands, work) for src, pin in zip(args.inputs, pins["field"], strict=True)]
        times = [[], []]
        for trial in range(8):
            for i in ((0, 1) if trial % 2 == 0 else (1, 0)):
                start = perf_counter_ns()
                for src in args.inputs:
                    grade(commands[i], src, work / "timed.jsonl")
                elapsed = (perf_counter_ns() - start) / 1e6
                if trial:
                    times[i].append(elapsed)
    report = {"dataset": pins["dataset"], "revision": pins["revision"], "generation": 0,
              "versions": versions, "python": runtime[0], "platform": platform.platform(), "workers": 4,
              "field": field, "elapsed_ms": times, "median_ms": [median(values) for values in times]}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    for shard in field:
        print(f"Shard {shard['shard']}: {shard['rows']} rows, {dict(shard['transitions'])}")
    print("Median time for three shards:", ", ".join(f"{v:.1f} ms" for v in report["median_ms"]))


if __name__ == "__main__":
    main()
