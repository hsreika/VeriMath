"""Grade original OpenR1 responses to questions that explicitly request a metric area."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import file_digest
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
from time import perf_counter_ns

import pyarrow.parquet as pq
from verimath import Verifier

PINS = {
    0: "fc09ca74674fdb9b2586b562ec494b94a80b90a899e3550492b952a213e7e7aa",
    1: "9c3aa4f99ccc3c3a9a3ca7e9da5d88335fc4a062e1f2972d9099b7cacf56b7ea",
    19: "578fa30d9685b7781904305c3c4f122e86f2ac4e9a9408cb72b6e08c0f53eaa8",
}
LENGTH = r"(?:milli|centi|kilo)?met(?:er|re)s?"
AREA = rf"square ({LENGTH})"
REQUEST = re.compile(rf"(?:\bin\s+|\bhow many\s+|\$(?:\\qquad|\\quad)\$\s+){AREA}\b", re.I)
NUMBER = r"[0-9]+(?:\.[0-9]+)?"
END = re.compile(rf"({NUMBER})\}}\s*(?:\\\]|\\\))?\s*(?:{AREA})?\.?\s*")


def square_metres(length):
    for prefix, scale in [("milli", Fraction(1, 1000)), ("centi", Fraction(1, 100)), ("kilo", 1000)]:
        if length.startswith(prefix):
            return scale**2
    return 1


def select(shards):
    rows = []
    for (shard, pin), path in zip(PINS.items(), shards, strict=True):
        with path.open("rb") as source:
            assert file_digest(source, "sha256").hexdigest() == pin, path
        with pq.ParquetFile(path) as table:
            index = 0
            for batch in table.iter_batches(columns=["uuid", "problem", "answer", "generations"], batch_size=64):
                for item in batch.to_pylist():
                    matches = REQUEST.findall(item["problem"])
                    key = item["answer"].strip()
                    if len(matches) == 1 and re.fullmatch(NUMBER, key):
                        for generation, text in enumerate(item["generations"]):
                            rows.append((shard, index, item["uuid"], generation, matches[0].lower(), key, text))
                    index += 1
    return rows


def baseline(exe, rows):
    records = [{"id": i, "expected": key, "actual": text, "completion": True}
               for i, (*_, key, text) in enumerate(rows)]
    payload = "".join(json.dumps(row) + "\n" for row in records).encode()
    cmd = [str(exe.resolve()), "-Im", "verimath"]
    run = subprocess.run([*cmd, "batch"], input=payload, capture_output=True)
    assert run.returncode in (0, 1, 2), run.stderr
    results = [json.loads(line) for line in run.stdout.splitlines()]
    assert [r["id"] for r in results] == list(range(len(records)))
    return subprocess.check_output([*cmd, "--version"], text=True).strip(), [r["result"] for r in results]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=3, type=Path, help="all/train shards 0, 1, 19 in order")
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = select(args.shards)
    previous, old = baseline(args.baseline_python, rows)
    plain = Verifier(completion=True, workers=1)
    lengths = {length for *_, length, key, text in rows}
    graders = {(length, required): Verifier(unit="square " + length, require_unit=required, completion=True, workers=1)
               for length in lengths for required in (True, False)}
    jobs = {"plain": [], "area": [], "label_required": []}
    cases = []
    controls = 0
    for row, original in zip(rows, old, strict=True):
        shard, index, uuid, generation, length, key, text = row
        tail = text.rpartition(r"\boxed{")
        end = END.fullmatch(tail[2]) if tail[1] else None
        case = dict(shard=shard, row=index, uuid=uuid, generation=generation, key=key, unit="square " + length)
        if end:
            case["submitted"] = end[1]
            case["submitted_unit"] = "square " + end[2] if end[2] else None
        for mode, verifier in [("plain", plain), ("area", graders[length, False]),
                               ("label_required", graders[length, True])]:
            result = verifier.verify(key, text)
            if mode == "plain":
                assert all(getattr(result, field) == value for field, value in original.items()), case
            if result.equivalent is not None:
                assert end and (mode != "label_required" or end[2]), case
                unit = end[2] or length
                agrees = Fraction(end[1]) * square_metres(unit) == Fraction(key) * square_metres(length)
                assert result.equivalent == agrees, case
            case[mode] = result.status
            jobs[mode].append((verifier.verify, key, text))
        if generation == 0:
            # Construct metric conversions independently from the squared linear factors.
            target = "cm" if length.startswith("kilo") or length.startswith("met") else "m"
            target_scale = Fraction(1, 10000) if target == "cm" else 1
            converted = Fraction(key) * square_metres(length) / target_scale
            for answer, wanted in [(f"{converted} {target}²", True), (f"{converted + 1} {target}²", False),
                                   (f"{converted} {target}", False), (str(key), None)]:
                assert graders[length, True].verify(key, answer).equivalent is wanted, (case, answer)
                controls += 1
        cases.append(case)
    times = {mode: [] for mode in jobs}
    modes = list(jobs)
    for trial in range(12):
        offset = trial % len(modes)
        for mode in modes[offset:] + modes[:offset]:
            start = perf_counter_ns()
            statuses = [grade(key, text).status for grade, key, text in jobs[mode]]
            elapsed = (perf_counter_ns() - start) / 1e6
            assert statuses == [case[mode] for case in cases]
            if trial:
                times[mode].append(elapsed)
    report = dict(dataset="open-r1/OpenR1-Math-220k", revision="e4e141ec9dea9f8326f4d347be56105859b2bd68",
                  shard_sha256=PINS, baseline=previous, candidate=version("verimath"), pyarrow=version("pyarrow"),
                  python=platform.python_version(), system=platform.platform(), processor=platform.processor(),
                  question_rows=sum(c["generation"] == 0 for c in cases), unique_uuids=len({c["uuid"] for c in cases}),
                  responses=len(rows), constructed_controls=controls, warm_sweep_ms=times,
                  statuses={mode: dict(Counter(c[mode] for c in cases)) for mode in jobs}, cases=cases)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(report["question_rows"], "question rows,", report["unique_uuids"], "distinct IDs,", len(rows), "responses")
    print(report["statuses"], {m: round(median(t), 3) for m, t in times.items()}, "median ms")


if __name__ == "__main__":
    main()
