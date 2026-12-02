"""Measure percent and ratio grading on the first generations in two pinned OpenR1 shards."""
import argparse
from collections import Counter
from fractions import Fraction
from functools import lru_cache
from hashlib import file_digest, sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
from time import perf_counter_ns

import pyarrow.parquet as pq

from openr1_choices import SHARDS

HERE = Path(__file__).resolve().parent
DECIMAL = r"[+-]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)"
PERCENT = r"(?:\\?%|％)"
KEY = re.compile(rf"({DECIMAL})\s*({PERCENT})?")
BOX = re.compile(rf"\\boxed\{{\s*({DECIMAL})\s*({PERCENT})?\s*\}}\s*"
                 rf"({PERCENT})?\s*(\\\)|\\\]|\${{1,2}})?\s*({PERCENT})?\s*\.?\s*$")


def scan(shards):
    """Select by answer spelling before grading or assigning a rubric."""
    for shard, (path, digest) in enumerate(zip(shards, SHARDS, strict=True)):
        with path.open("rb") as stream:
            if file_digest(stream, "sha256").hexdigest() != digest:
                raise ValueError(f"unexpected source shard {shard}")
        index = -1
        with pq.ParquetFile(path) as table:
            for batch in table.iter_batches(columns=["uuid", "problem", "answer", "generations"], batch_size=64):
                for row in batch.to_pylist():
                    index += 1
                    key = KEY.fullmatch(row["answer"].strip())
                    if not key or not row["generations"]:
                        continue
                    text = row["generations"][0]
                    final = text.strip()
                    if final.startswith("<think>"):
                        _, closing, final = final[7:].partition("</think>")
                        if not closing:
                            continue
                    if final.count(r"\boxed{") != 1:
                        continue
                    box = BOX.search(final, final.rfind(r"\boxed{"))
                    if not box:
                        continue
                    marked = [t for t in (box[2], box[3], box[5]) if t]
                    if len(marked) > 1 or not (key[2] or marked):
                        continue
                    yield (f"{shard}/{index}", row, key, box, bool(marked))


# Reviewed before running either verifier. All other selected prompts ask for a
# percentage, show a percent blank, or label their requested result in percents.
RATIO = {"0/908", "0/2989", "0/9491", "1/3960", "1/4243"}
WITHHELD = {
    "0/9879": "The question asks whether and by how much the yield changes.",
    "0/11184": "Two probability blanks share one answer key.",
    "1/9530": "The answer must describe the direction of a share change.",
    "1/10070": "The bare key has no explicit output scale in the question.",
}


def ratio(value, marked, unit):
    return Fraction(value) / (100 if marked or unit == "percent" else 1)


def timed(functions, expected):
    measurements = {name: [] for name in functions}
    for repeat in range(22):
        names = list(functions)
        start_index = repeat % len(names)
        for name in names[start_index:] + names[:start_index]:
            start = perf_counter_ns()
            grades = functions[name]()
            elapsed = perf_counter_ns() - start
            assert grades == expected
            if repeat:
                measurements[name].append(elapsed)
    return {k: {"median_us": statistics.median(v) / 1000, "p95_us": sorted(v)[19] / 1000,
                "ns": v} for k, v in measurements.items()}


def main():
    from decimal import Decimal
    from verimath import Verifier

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    verifiers = {unit: Verifier(unit=unit, extraction="completion") for unit in ("percent", "ratio")}
    rows, fields, summary, controls, short = [], [], Counter(), Counter(), []
    withheld = {}
    for loc, row, key, box, marked in scan(args.shards):
        if loc in WITHHELD:
            withheld[loc] = WITHHELD[loc]
            continue
        unit = "ratio" if loc in RATIO else "percent"
        expected, actual = row["answer"], row["generations"][0]
        target = ratio(key[1], key[2], unit)
        label = target == ratio(box[1], marked, unit)
        verifier = verifiers[unit]
        verdict = verifier.verify(expected, actual)
        if verdict.equivalent is not None and verdict.equivalent != label:
            raise AssertionError((loc, verdict.status, label))
        summary[verdict.status] += 1
        fields.append((expected, actual))
        rows.append({"row": loc, "uuid": row["uuid"], "unit": unit, "key": expected,
                     "submitted": box[1], "percent_sign": marked, "match": label,
                     "status": verdict.status, "completion_sha256": sha256(actual.encode()).hexdigest()})
        # Change only the final numeral. All surrounding reasoning and formatting are preserved.
        start = actual.rindex(r"\boxed{") + box.start(1) - box.start()
        stop = start + len(box[1])
        assert actual[start:stop] == box[1]
        for power in [-2, 0, 2]:
            number = Decimal(box[1]).scaleb(power)
            candidate = actual[:start] + format(number, "f") + actual[stop:]
            truth = ratio(number, marked, unit) == target
            if power:
                assert not truth
                decision = verifier.verify(expected, candidate)
                assert decision.equivalent in (False, None)
                controls[decision.status] += 1
            short.append((unit, expected, format(number, "f") + ("%" if marked else ""), truth))
    assert withheld == WITHHELD and RATIO <= {row["row"] for row in rows}
    payload = "".join(json.dumps({"id": i, "expected": k, "actual": a}) + "\n"
                      for i, (k, a) in enumerate(fields))
    def plain(python):
        run = subprocess.run([python, "-Im", "verimath", "batch", "--completion"],
                             input=payload.encode(), capture_output=True)
        if run.returncode not in (0, 2):
            raise RuntimeError(run.stderr.decode())
        results = [json.loads(line) for line in run.stdout.splitlines()]
        assert [r["id"] for r in results] == list(range(len(fields)))
        return [r["result"] for r in results]
    previous = plain(str(args.baseline_python.absolute()))
    assert plain(sys.executable) == previous
    for row, old in zip(rows, previous, strict=True):
        row["default_status"] = old["status"]

    def fraction_answer(text, unit):
        parsed = KEY.fullmatch(text.strip())
        return ratio(parsed[1], parsed[2], unit)
    uncached = {u: Verifier(unit=u, extraction="completion", cache_size=0) for u in verifiers}
    cached_key = lru_cache(maxsize=128)(fraction_answer)
    time_data = timed({
        "verimath": lambda: [verifiers[u].verify(k, a).equivalent for u, k, a, _ in short],
        "verimath_no_cache": lambda: [uncached[u].verify(k, a).equivalent for u, k, a, _ in short],
        "python_fraction_cached_key": lambda: [cached_key(k, u) == fraction_answer(a, u)
                                               for u, k, a, _ in short],
        "python_fraction": lambda: [fraction_answer(k, u) == fraction_answer(a, u) for u, k, a, _ in short],
    }, [label for _, _, _, label in short])
    # Recompute selected quantities from their questions, independent of either verifier.
    by_location = {r["row"]: r for r in rows}
    only_one_divisor = sum((n % 4 == 0) != (n % 5 == 0) for n in range(1, 1001))
    draw = Fraction(80 - 60, 100)
    remaining = 100 * Fraction(249, 250) ** 50
    assert Fraction(only_one_divisor, 10) == Fraction(by_location["0/114"]["submitted"])
    assert draw == Fraction(by_location["0/908"]["submitted"])
    assert 100 * Fraction(500 - 40, 500) == Fraction(by_location["1/7125"]["submitted"])
    assert round(remaining, 3) == Fraction("81.840")
    assert all(remaining != Fraction(by_location["1/3680"][k]) for k in ("key", "submitted"))
    baseline_version = subprocess.check_output(
                  [str(args.baseline_python.absolute()), "-Ic", "from importlib.metadata import version; print(version('verimath'))"],
                  text=True).strip()
    report = {"verimath": version("verimath"), "baseline": baseline_version,
              "platform": platform.platform(), "python": platform.python_version(),
              "recalculated": {"integer_count": only_one_divisor, "draw_probability": str(draw),
                               "barrel_percentage_12_places": f"{float(remaining):.12f}"},
              "shard_sha256": SHARDS, "withheld": withheld, "original": summary,
              "default": Counter(r["status"] for r in previous), "wrong_scale": controls,
              "rows": rows, "timing_pairs": len(short), "timings": time_data}
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf8")
    print(f"{len(rows)} original answers: {dict(summary)}; {len(withheld)} withheld")
    print(f"Default {baseline_version}/{report['verimath']}: {dict(report['default'])}; factor-of-100 controls: {dict(controls)}")
    print(f"{len(short)} short decimal pairs, median per sweep: "
          + ", ".join(f"{k} {v['median_us']:.1f} us" for k, v in time_data.items()))


if __name__ == "__main__":
    main()
