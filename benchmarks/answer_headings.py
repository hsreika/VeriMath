"""Compare complete OpenR1 verdicts and replay labelled answer declarations using installed wheels."""
import argparse
from collections import Counter
from fractions import Fraction
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from markdown_answers import DECISIONS, controls
from openr1_import import digest, grade

HERE = Path(__file__).resolve().parent


def replay(source, ref, commands, work, sample):
    assert digest(source) == ref["input_sha256"]
    old, new = work / "old", work / "new"
    summaries = [grade(command, source, dest) for command, dest in zip(commands.values(), (old, new), strict=True)]
    assert digest(old) == ref["verified"][1]
    transitions, recovered, withdrawn = Counter(), [], []
    same = 0
    with source.open("rb") as src, old.open("rb") as baseline, new.open("rb") as candidate:
        for line, (raw, a, b) in enumerate(zip(src, baseline, candidate, strict=True), 1):
            if line <= 1024:
                sample.write(raw)
            if a == b:
                same += 1
                continue
            row, first, second = map(json.loads, (raw, a, b))
            assert first["line"] == second["line"] == line
            assert first.get("id") == second.get("id") == row["id"]
            before, after = first["result"]["status"], second["result"]["status"]
            transitions[f"{before} -> {after}"] += 1
            if after in DECISIONS:
                final = row["actual"].split("</think>")[-1]
                boxes = re.findall(r"\\boxed\{(-?\d+(?:\.\d+)?)\}", final)
                assert before not in DECISIONS and len(boxes) == final.count(r"\boxed{") == 1
                assert (Fraction(boxes[0]) == Fraction(row["expected"])) == (after == "equivalent")
                recovered.append(dict(line=line, key=row["expected"], submitted=boxes[0], status=after))
            if before in DECISIONS:
                assert after == "inconclusive"
                withdrawn.append(dict(line=line, previous=before, reason=second["result"]["message"]))
    assert same + sum(transitions.values()) == ref["rows"] == summaries[0]["rows"] == summaries[1]["rows"]
    return dict(shard=ref["shard"], rows=ref["rows"], identical=same, transitions=transitions,
                recovered=recovered, withdrawn=withdrawn, input_sha256=ref["input_sha256"],
                before_sha256=digest(old), after_sha256=digest(new), summaries=summaries)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", nargs=3, type=Path, help="Pinned generation-zero JSONL from shards 0, 1 and 19")
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--candidate-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    commands, runtimes = {}, []
    for n, exe in [(29, args.baseline_python), (30, args.candidate_python)]:
        cmd = [str(exe.absolute()), "-Im", "verimath"]
        assert subprocess.check_output([*cmd, "--version"], text=True).strip() == f"verimath 0.1.0-rc.{n}"
        runtimes.append(subprocess.check_output([cmd[0], "-V"], text=True).strip())
        commands[f"rc{n}"] = [*cmd, "batch"]
    assert runtimes[0] == runtimes[1]
    reference = json.loads((HERE / "parallel-jsonl-results.json").read_bytes())
    with TemporaryDirectory() as directory:
        work = Path(directory)
        sample, output = work / "sample", work / "verdicts"
        with sample.open("wb") as stream:
            field = [replay(path, ref, commands, work, stream)
                     for path, ref in zip(args.inputs, reference["field"], strict=True)]
        labelled = {name: controls(cmd, work, ("completions.json", "answer-headings.json"))
                    for name, cmd in commands.items()}
        assert not labelled["rc30"]["disagreements"]
        samples = {name: [] for name in commands}
        hashes = {}
        for i in range(12):
            for name in (reversed(commands) if i % 2 else commands):
                start = perf_counter_ns()
                summary = grade(commands[name], sample, output)
                elapsed = perf_counter_ns() - start
                checksum = digest(output)
                assert summary["rows"] == 3072 and hashes.setdefault(name, checksum) == checksum
                if i:
                    samples[name].append(elapsed)
        timing = {name: dict(median_ms=median(ns)/1e6, p95_ms=max(ns)/1e6, samples_ns=ns)
                  for name, ns in samples.items()}
        report = dict(dataset=reference["dataset"], revision=reference["revision"], generation=0,
                      python=runtimes[0], platform=platform.platform(), field=field, controls=labelled,
                      timed_rows=3072, timed_input_sha256=digest(sample), timed_verdict_sha256=hashes, timing=timing)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    for shard in field:
        print(f"Shard {shard['shard']}: {len(shard['recovered'])} new decisions, "
              f"{len(shard['withdrawn'])} withdrawn, {shard['identical']} byte-identical verdicts")
    for name in commands:
        print(f"{name}: {len(labelled[name]['disagreements'])}/{labelled[name]['total']} control disagreements, "
              f"{timing[name]['median_ms']:.2f} ms median, {timing[name]['p95_ms']:.2f} ms p95 on 3,072 rows")


if __name__ == "__main__":
    main()
