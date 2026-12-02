"""Evaluate question-declared units and unit substitutions on pinned OpenR1 answers."""

import argparse
import hashlib
import json
import platform
import re
import statistics
import subprocess
import sys
from collections import Counter
from fractions import Fraction
from importlib.metadata import version
from pathlib import Path
from time import perf_counter_ns

from absolute_tolerance import rational, submission
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS

UNITS = {
    "minutes": ("min", "h"),
    "hours": ("h", "min"),
    "seconds": ("s", "min"),
    "days": ("d", "h"),
    "meters": ("m", "cm"),
    "kilometers": ("km", "m"),
    "centimeters": ("cm", "mm"),
    "grams": ("g", "kg"),
    "kilograms": ("kg", "g"),
    "millimeters": ("mm", "m"),
    "liters": ("L", "mL"),
    "milliliters": ("mL", "L"),
}
REQUEST = re.compile(r"\bhow many\s+(" + "|".join(UNITS) + r")\b", re.IGNORECASE)
# Two single-question records with unambiguous unit-bearing keys. Physical
# indices disambiguate repeated UUIDs in the source shards.
MINUTE_KEYS = {
    (1, 1923): ("a1054bcf-0826-5e8a-9f8b-d166ab3c8ba2", 24),
    (1, 4016): ("43275214-7860-5211-9886-67d4229b047c", 90),
}
BASIN = "b6b58e12-"
KINDS = ("original", "converted", "wrong_scale", "wrong_dimension")


def replace_box(text, contents):
    start = text.rindex(r"\boxed{") + len(r"\boxed{")
    depth = 1
    for i in range(start, len(text)):
        depth += int(text[i] == "{") - int(text[i] == "}")
        if depth == 0:
            return text[:start] + contents + text[i:]
    raise ValueError("unclosed terminal box")


def select(shards):
    import pyarrow.parquet as pq

    selected, seen = [], set()
    basin = None
    for shard, (path, expected_digest) in enumerate(zip(shards, SHARDS, strict=True)):
        with path.open("rb") as source:
            if hashlib.file_digest(source, "sha256").hexdigest() != expected_digest:
                raise ValueError(f"unexpected contents of shard {shard}")
        index = -1
        with pq.ParquetFile(path) as table:
            for batch in table.iter_batches(
                columns=["uuid", "problem", "answer", "generations"], batch_size=64
            ):
                for row in batch.to_pylist():
                    index += 1
                    if (
                        basin is None
                        and (row["uuid"] or "").startswith(BASIN)
                        and row["answer"] == "45"
                    ):
                        for gen, text in enumerate(row["generations"]):
                            if (
                                submission(text) == Fraction(3, 4)
                                and "hours" in text.split("</think>")[-1]
                            ):
                                basin = (row["uuid"], shard, index, gen, text)
                                break
                    question = " ".join(row["problem"].split())
                    if question in seen:
                        continue
                    if (shard, index) in MINUTE_KEYS:
                        uuid, key = MINUTE_KEYS[shard, index]
                        assert row["uuid"] == uuid and row["answer"] == str(key) + r" \text{ minutes}"
                        word = "minutes"
                    else:
                        matches = REQUEST.findall(question)
                        key = rational(row["answer"])
                        if len(matches) != 1 or key is None:
                            continue
                        word = matches[0].lower()
                    for gen, text in enumerate(row["generations"]):
                        value = submission(text)
                        if value is None:
                            continue
                        seen.add(question)
                        unit, alternative = UNITS[word]
                        selected.append(
                            {
                                "id": row["uuid"],
                                "index": index,
                                "shard": shard,
                                "generation": gen,
                                "reference": row["answer"],
                                "key": Fraction(key),
                                "value": value,
                                "text": text,
                                "unit": unit,
                                "alternative": alternative,
                            }
                        )
                        break
    assert basin is not None
    return selected, basin


def grade_batch(python, records):
    payload = b"".join(json.dumps(row, ensure_ascii=False).encode() + b"\n" for row in records)
    proc = subprocess.run(
        [str(python), "-Im", "verimath", "batch", "--completion"],
        input=payload,
        capture_output=True,
        timeout=60,
        check=True,
    )
    output = [json.loads(line) for line in proc.stdout.splitlines()]
    assert [r["id"] for r in output] == [r["id"] for r in records]
    return [r["result"]["status"] for r in output]


def timed(implementations, labels):
    samples = {name: [] for name in implementations}
    for run in range(22):
        names = list(implementations)
        start = run % len(names)
        for name in names[start:] + names[:start]:
            now = perf_counter_ns()
            actual = implementations[name]()
            elapsed = perf_counter_ns() - now
            assert actual == labels
            if run:
                samples[name].append(elapsed)
    return {
        name: {"median_ms": statistics.median(v) / 1e6, "p95_ms": sorted(v)[19] / 1e6, "samples_ns": v}
        for name, v in samples.items()
    }


def main():
    from pint import DimensionalityError, UnitRegistry
    from verimath import Verifier

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    baseline = args.baseline_python.absolute()
    old_version = subprocess.check_output(
        [str(baseline), "-Ic", "from importlib.metadata import version; print(version('verimath'))"],
        text=True,
    ).strip()
    assert (old_version, version("verimath")) == ("0.1.0rc15", "0.1.0rc16")
    rows, (uid, sh, idx, gen, basin) = select(args.shards)
    registry = UnitRegistry(non_int_type=Fraction)
    records, plain, labels, membership = [], [], [], []
    for r in rows:
        unit, alternate = r["unit"], r["alternative"]
        converted = registry.Quantity(r["value"], unit).to(alternate).magnitude
        other = "kg" if unit not in ("kg", "g") else "min"
        cases = (
            r["text"],
            replace_box(r["text"], f"{converted} {alternate}"),
            replace_box(r["text"], f"{r['value']} {alternate}"),
            replace_box(r["text"], f"{r['value']} {other}"),
        )
        expected = (
            r["key"] == r["value"],
            r["key"] == r["value"],
            registry.Quantity(r["value"], alternate).to(unit).magnitude == r["key"],
            False,
        )
        assert expected == (True, True, False, False)
        for k, (text, label) in enumerate(zip(cases, expected, strict=True)):
            records.append(
                {"id": len(records), "expected": r["reference"], "actual": text, "unit": unit}
            )
            if k:
                value = (converted, r["value"], r["value"])[k - 1]
                symbol = (alternate, alternate, other)[k - 1]
                plain.append((str(r["key"]), unit, f"{value} {symbol}", label))
            labels.append(label)
            membership.append(KINDS[k])

    engines = {
        "rc15_exact": grade_batch(
            baseline, [{k: v for k, v in row.items() if k != "unit"} for row in records]
        ),
        "rc16_units": grade_batch(sys.executable, records),
    }
    counts = {}
    for name, results in engines.items():
        groups = {kind: Counter() for kind in KINDS}
        for kind, score, truth in zip(membership, results, labels, strict=True):
            groups[kind][score] += 1
            if score in ("equivalent", "not_equivalent"):
                assert (score == "equivalent") == truth, (name, kind, score)
        counts[name] = groups

    # Pin the observed coverage too, so a grader that abstains everywhere fails.
    assert len(rows) == 28
    for kind, status in zip(
        KINDS, ("equivalent", "equivalent", "not_equivalent", "not_equivalent"), strict=True
    ):
        assert counts["rc16_units"][kind] == {status: 27, "inconclusive": 1}

    # Parse each candidate on each sweep. Keys, declared units and the
    # registry are prepared outside the timer for both implementations.
    native_keys = {(k, u): Verifier(unit=u).prepare(k) for k, u, _, _ in plain}
    pint_keys = {(k, u): registry.Quantity(Fraction(k), u) for k, u, _, _ in plain}

    def native():
        return [native_keys[k, u].verify(v).equivalent for k, u, v, _ in plain]

    def pint():
        out = []
        for k, u, v, _ in plain:
            try:
                out.append(registry.Quantity(v).to(u) == pint_keys[k, u])
            except DimensionalityError:
                out.append(False)
        return out

    times = timed({"verimath": native, "pint": pint}, [label for *_, label in plain])

    rubric = Verifier(unit="min", require_unit=True, completion=True)
    corrected = replace_box(basin, "3/4 h")
    original = rubric.verify("45", basin)
    assert original.equivalent is None and rubric.verify("45", corrected).equivalent is True
    raw = json.dumps(records, ensure_ascii=False, separators=(",", ":")).encode()
    report = {
        "dataset": DATASET,
        "revision": REVISION,
        "shard_sha256": SHARDS,
        "input_sha256": hashlib.sha256(raw).hexdigest(),
        "source_rows": [
            {k: r[k] for k in ("id", "index", "shard", "generation", "unit")} for r in rows
        ],
        "counts": counts,
        "responses": len(rows),
        "timed_pairs": len(plain),
        "timings": times,
        "basin": {
            "id": uid,
            "shard": sh,
            "index": idx,
            "generation": gen,
            "status": original.status,
            "original_sha256": hashlib.sha256(basin.encode()).hexdigest(),
        },
        "versions": {
            "baseline": old_version,
            "candidate": version("verimath"),
            "pint": version("pint"),
            "python": platform.python_version(),
            "pyarrow": version("pyarrow"),
        },
        "platform": platform.platform(),
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(f"{len(rows)} original answers and {len(plain)} controlled submissions")
    for name, groups in counts.items():
        print(name, json.dumps(groups))
    for name, stats in times.items():
        print(f"{name} median {stats['median_ms']:.3f} ms, p95 {stats['p95_ms']:.3f} ms")


if __name__ == "__main__":
    main()
