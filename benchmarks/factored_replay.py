"""Compare two installed CLIs on three pinned OpenR1 shards and check each new grade."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from literal_coefficients import coefficients
from openr1_import import digest, grade


FACTORS = r"\(([^()]+)\)\s*\(([^()]+)\)"
BOX = re.compile(r"\\boxed\{(" + FACTORS + r")\}\s*(?:\\[\])]|\$+)?\s*\.?\s*$")


def expand(text):
    left, right = re.fullmatch(FACTORS, text.strip()).groups()
    result = Counter()
    for i, a in coefficients(left, "x")[0].items():
        for j, b in coefficients(right, "x")[0].items():
            result[i+j] += a*b
    return {i: a for i, a in result.items() if a}


def replay(source, pin, commands, work):
    assert digest(source) == pin["input_sha256"]
    outputs = [work / f"{n}.jsonl" for n in range(2)]
    summaries = [grade(cmd, source, out) for cmd, out in zip(commands, outputs, strict=True)]
    assert all(s["rows"] == pin["rows"] for s in summaries)
    changes = Counter()
    reviewed, controls = [], []
    with source.open("rb") as rows, outputs[0].open("rb") as old, outputs[1].open("rb") as new:
        for line, (raw, a, b) in enumerate(zip(rows, old, new, strict=True), 1):
            if a == b:
                continue
            row, before, after = map(json.loads, (raw, a, b))
            assert before["line"] == after["line"] == line
            assert row["id"] == before["id"] == after["id"]
            previous, current = before["result"]["status"], after["result"]["status"]
            changes[previous + " -> " + current] += 1
            assert previous not in {"equivalent", "not_equivalent"}, (line, previous, current)
            if current in {"equivalent", "not_equivalent"}:
                key = expand(row["expected"])
                submitted = BOX.search(row["actual"])[1]
                assert (expand(submitted) == key) == (current == "equivalent")
                expanded = "+".join(f"{key[i]}*x^{i}" for i in sorted(key))
                for adjustment in ("", "+1"):
                    controls.append({**row, "expected": expanded + adjustment})
                reviewed.append(dict(line=line, id=row["id"], key=row["expected"], submitted=submitted,
                                     coefficients={i: str(v) for i, v in sorted(key.items())}))
    path, output = work / "controls.jsonl", work / "controls-out.jsonl"
    path.write_text("".join(json.dumps(row) + "\n" for row in controls), encoding="utf-8")
    grade(commands[1], path, output)
    statuses = [json.loads(s)["result"]["status"] for s in output.read_bytes().splitlines()]
    assert statuses == ["equivalent", "not_equivalent"] * len(reviewed)
    return dict(shard=pin["shard"], rows=pin["rows"], input_sha256=pin["input_sha256"],
                identical=pin["rows"]-sum(changes.values()), transitions=dict(changes), reviewed=reviewed,
                expanded_controls=len(reviewed), wrong_controls=len(reviewed))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path, nargs=3)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--candidate-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    pins = json.loads(Path(__file__).with_name("parallel-jsonl-results.json").read_bytes())
    interpreters = [str(p.resolve()) for p in (args.baseline_python, args.candidate_python)]
    commands = [[exe, "-Im", "verimath", "batch", "--workers", "4"] for exe in interpreters]
    versions = [subprocess.check_output([exe, "-Im", "verimath", "--version"], text=True).strip()
                for exe in interpreters]
    with TemporaryDirectory() as directory:
        field = [replay(src, pin, commands, Path(directory)) for src, pin in zip(args.inputs, pins["field"], strict=True)]
    report = dict(versions=versions, dataset=pins["dataset"], revision=pins["revision"], field=field)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for part in field:
        print(f"Shard {part['shard']}: {len(part['reviewed'])} new decisions, {part['identical']} identical verdicts")


if __name__ == "__main__":
    main()
