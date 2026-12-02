"""Replay RC27 and RC28 on pinned OpenR1 exports and check the new answer decisions."""
import argparse
from collections import Counter
from contextlib import ExitStack
from fractions import Fraction
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from openr1_import import digest, grade

HERE = Path(__file__).resolve().parent
DECISIONS = {"equivalent", "not_equivalent"}


def read_value(raw, choices):
    # Independent of the native parser. These are the exact scalar and label
    # forms found among the additional decisions on the three pinned shards.
    raw = raw.strip()
    if choices:
        wrapper = re.fullmatch(r"\\(?:text|mathrm|textbf)\{([^{}]+)\}", raw)
        if wrapper:
            raw = wrapper[1].strip()
        match = re.fullmatch(r"\(([A-Z])\)|([A-Z])", raw)
        assert match, raw
        value = next(label for label in match.groups() if label)
        assert value in choices
        return value
    match = re.fullmatch(r"\\[dt]?frac\{(\\pi|\d+)\}\{(\d+)\}|(\\pi|\d+)(?:/(\d+))?", raw)
    assert match, raw
    a, b, c, d = match.groups()
    top, bottom = a or c, int(b or d or 1)
    return (top == r"\pi", Fraction(1 if top == r"\pi" else int(top), bottom))


def independent_answer(row):
    line = row["actual"].strip().splitlines()[-1]
    heading = re.fullmatch(r"\s*\*\*(?:(?:final |correct )?answer)(?::\*\*|\*\*:?)\s*(.*?)\s*\.?\s*", line, re.I)
    assert heading, line
    value = heading[1]
    for left, right in [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]:
        if value.startswith(left):
            assert value.endswith(right)
            value = value[len(left):-len(right)].strip()
            break
    if value.startswith(r"\boxed{"):
        assert value.endswith("}")
        value = value[7:-1].strip()
    choices = row.get("choices")
    return read_value(value, choices) == read_value(row["expected"], choices)


def replay(work, shard, ref, commands, sample):
    source, old, new = [work / n for n in ("source", "old", "new")]
    subprocess.run([sys.executable, "-Im", "verimath.openr1", str(shard), "-o", str(source)], check=True)
    assert digest(source) == ref["jsonl_sha256"]
    before, after = [grade(cmd, source, dest) for cmd, dest in zip(commands, (old, new), strict=True)]
    assert digest(old) == ref["verdicts_sha256"] and before == ref["current"]
    transitions, withdrawals, differences = Counter(), [], []
    same = checked = 0
    with ExitStack() as stack:
        files = [stack.enter_context(p.open("rb")) for p in (source, old, new)]
        for line, (raw, first, second) in enumerate(zip(*files, strict=True), 1):
            if line <= 1024:
                sample.write(raw)
            if first == second:
                same += 1
                continue
            row, a, b = map(json.loads, (raw, first, second))
            assert a["line"] == b["line"] == line and a.get("id") == b.get("id") == row["id"]
            prior, current = a["result"]["status"], b["result"]["status"]
            transitions[f"{prior} to {current}"] += 1
            if current in DECISIONS:
                assert prior not in DECISIONS
                assert independent_answer(row) == (current == "equivalent")
                checked += 1
                if current == "not_equivalent":
                    differences.append(line)
            if prior in DECISIONS:
                assert current not in DECISIONS
                withdrawals.append(dict(line=line, status=prior, reason=b["result"]["message"]))
    assert before["rows"] == after["rows"] == same + sum(transitions.values())
    return dict(shard=ref["shard"], rows=after["rows"], identical=same, compared_to_label_or_value=checked,
                transitions=transitions, withdrawn=withdrawals, new_differences=differences, baseline=before,
                candidate=after, input_sha256=ref["jsonl_sha256"], verdicts_sha256=digest(new))


def controls(cmd, work, files=("completions.json",)):
    rows = [row for file in files for row in json.loads((HERE.parent / "fixtures" / file).read_bytes())]
    src, dest = work / "controls", work / "control-verdicts"
    src.write_bytes(b"".join(json.dumps({**row, "completion": True}).encode() + b"\n" for row in rows))
    grade(cmd, src, dest)
    wrong = []
    for row, raw in zip(rows, dest.read_bytes().splitlines(), strict=True):
        status = json.loads(raw)["result"]["status"]
        verdict = (status == "equivalent") if status in DECISIONS else None
        if verdict is not row["completion"]:
            wrong.append(dict(id=row["id"], expected=row["completion"], observed=status))
    return dict(total=len(rows), disagreements=wrong)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=3, type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    interpreters = {"rc27": str(args.baseline_python.absolute()), "rc28": sys.executable}
    commands = {}
    for name, python in interpreters.items():
        cmd = [python, "-Im", "verimath"]
        assert subprocess.check_output([*cmd, "--version"], text=True).strip() == "verimath 0.1.0-rc." + name[2:]
        commands[name] = [*cmd, "batch"]
    docs = [json.loads((HERE / f"openr1-import-{suffix}.json").read_bytes()) for suffix in ("results", "holdout")]
    refs = [s for d in docs for s in d["shards"]]
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        source, out = work / "sample", work / "verdicts"
        with source.open("wb") as sample:
            field = [replay(work, path, ref, commands.values(), sample) for path, ref in zip(args.shards, refs, strict=True)]
        tests = {k: controls(cmd, work) for k, cmd in commands.items()}
        assert not tests["rc28"]["disagreements"]
        times = {k: [] for k in commands}
        hashes = {}
        for i in range(12):
            for name in (("rc27", "rc28") if i % 2 == 0 else ("rc28", "rc27")):
                start = perf_counter_ns()
                result = grade(commands[name], source, out)
                elapsed = perf_counter_ns() - start
                checksum = digest(out)
                assert result["rows"] == 3072 and hashes.setdefault(name, checksum) == checksum
                if i:
                    times[name].append(elapsed)
        result = dict(dataset=docs[0]["dataset"], revision=docs[0]["revision"], split="all/train", generation=0,
                      python=platform.python_version(), platform=platform.platform(), field=field, controls=tests,
                      samples=3072, timed_input_sha256=digest(source), verdict_hashes=hashes,
                      timing={k: dict(median_ms=median(v)/1e6, p95_ms=max(v)/1e6, samples_ns=v) for k, v in times.items()})
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")
    for shard in field:
        print(f"Shard {shard['shard']}: {shard['compared_to_label_or_value']} verified additions, "
              f"{len(shard['withdrawn'])} decisions withdrawn")
    for k in commands:
        print(f"{k}: {len(tests[k]['disagreements'])}/{tests[k]['total']} control disagreements, "
              f"{result['timing'][k]['median_ms']:.2f} ms median on 3,072 rows")


if __name__ == "__main__":
    main()
