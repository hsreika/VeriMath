"""Replay signed powers on OpenR1 and audit AQuA's solar-to-lunar mass ratios."""

import argparse
from collections import Counter
from fractions import Fraction as F
from importlib.metadata import version
import json
from math import comb
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import pyarrow.parquet as pq
from verimath import Verifier, _native

from choice_records import SPLITS
from openr1_import import digest, grade


# Exact final values transcribed from the original model answers. The lottery
# question asks for an estimate, and its stored key has three significant digits.
SMALL = {
    (0, 7994): (F("0.000000815"), r"8.15 \times 10^{-7}"),
    (1, 6458): (F(12, 2**12), r"\dfrac{3}{1024}"),
    (1, 6544): (round(F(100, comb(45, 6)), 7), r"1.23 \times 10^{-5}"),
}
LARGE = {
    (19, 7594): F(2**1007) + F(1, 2**1007),
    (19, 9408): F(1, 2**2023),
}


def replay(inputs, baseline):
    pins = json.loads(Path(__file__).with_name("openr1-generations-results.json").read_bytes())["shards"]
    graders = {bits: Verifier(completion=True, bits=bits) for bits in (1024, 2048)}
    field = {}
    with TemporaryDirectory() as folder:
        paths = [Path(folder) / name for name in ("old.jsonl", "new.jsonl")]
        for shard, source in zip((0, 1, 19), inputs, strict=True):
            pin = pins[str(shard)]
            assert digest(source) == pin["export_sha256"]
            for exe, output in zip((baseline, sys.executable), paths, strict=True):
                report = grade([exe, "-Im", "verimath", "batch"], source, output)
                assert report["rows"] == pin["responses"]
            assert digest(paths[0]) == pin["verdict_sha256"]
            identical = 0
            changes = Counter()
            reviewed = []
            with paths[0].open("rb") as old, paths[1].open("rb") as new, source.open("rb") as rows:
                for a, b, raw in zip(old, new, rows, strict=True):
                    if a == b:
                        identical += 1
                        continue
                    before, after = [json.loads(line)["result"]["status"] for line in (a, b)]
                    changes[before + " to " + after] += 1
                    assert before not in ("equivalent", "not_equivalent")
                    row = json.loads(raw)
                    coord = (shard, row["source_row"])
                    if after in ("equivalent", "not_equivalent"):
                        value, submitted = SMALL[coord]
                        assert after == "equivalent" and r"\boxed{" + submitted + "}" in row["actual"]
                        bits = 1024
                    elif coord in LARGE:
                        assert after == "resource_limit_exceeded"
                        value = LARGE[coord]
                        bits = 2048
                    else:
                        continue
                    grader = graders[bits]
                    assert grader.verify(str(value), row["expected"]).equivalent is True
                    assert grader.verify(str(value), row["actual"]).equivalent is True
                    assert grader.verify(str(value * 10), row["actual"]).equivalent is False
                    reviewed.append([row["source_row"], row["generation"], bits])
            field[shard] = dict(rows=pin["responses"], identical=identical, changes=changes,
                                reviewed=reviewed, verdict_sha256=digest(paths[1]))
    return field


SCI = re.compile(r"(\d+(?:\.\d+)?)\s*×\s*10\^(?:\(([−+-]?\d+)\)|([−+-]?\d+))")
QUESTION = re.compile(r"The mass of the sun is approximately (.+?) kg and the mass of the moon "
                      r"is approximately (.+?) kg\. The mass of the sun is approximately how "
                      r"many times the mass of the moon\?")


def number(text):
    match = SCI.fullmatch(text)
    if match is None:
        raise ValueError(text)
    exponent = (match[2] or match[3]).replace("−", "-")
    return F(match[1]) * F(10) ** int(exponent)


def ratios(path):
    assert digest(path) == SPLITS["train"]
    native = Verifier(cache_size=0)
    calls, report = [], []
    offset = 0
    for batch in pq.ParquetFile(path).iter_batches(columns=["question", "options", "correct"]):
        for index, row in enumerate(batch.to_pylist(), offset):
            question = QUESTION.fullmatch(row["question"])
            if not question:
                continue
            target = number(question[1]) / number(question[2])
            options = [option.split(")", 1)[1].strip() for option in row["options"]]
            values = list(map(number, options))
            errors = [abs(v - target) for v in values]
            assert errors.count(min(errors)) == 1
            nearest = errors.index(min(errors))
            report.append(dict(row=index, ratio=str(target), keyed=row["correct"],
                               nearest="ABCDE"[nearest], closest_value=str(values[nearest])))
            calls.extend((str(values[nearest]), option, i == nearest) for i, option in enumerate(options))
        offset += len(batch)
    assert calls

    def fraction(key, actual):
        return F(key) == number(actual)

    def verimath(key, actual):
        return native.verify(key, actual).equivalent

    times = {fn.__name__: [] for fn in (fraction, verimath)}
    sweeps = 16
    truth = [expected for _, _, expected in calls]
    for trial in range(32):
        for fn in ((fraction, verimath) if trial % 2 else (verimath, fraction)):
            start = perf_counter_ns()
            observed = [[fn(key, actual) for key, actual, _ in calls] for _ in range(sweeps)]
            elapsed = perf_counter_ns() - start
            assert all(results == truth for results in observed)
            if trial:
                times[fn.__name__].append(elapsed)
    return dict(questions=report, options=len(calls), sweeps_per_trial=sweeps, trial_ns=times,
                median_us={name: median(seq)/(sweeps*1000) for name, seq in times.items()},
                p95_us={name: sorted(seq)[29]/(sweeps*1000) for name, seq in times.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("aqua_train", type=Path)
    parser.add_argument("exports", type=Path, nargs=3, help="RC54 all-generation exports for shards 0, 1, 19")
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    field = replay(args.exports, args.baseline_python.resolve())
    audit = ratios(args.aqua_train)
    print("OpenR1 checked:", sum(s["rows"] for s in field.values()), "responses")
    for n, s in field.items():
        print("Shard", n, "identical records:", s["identical"], "reviewed:", s["reviewed"])
    print("AQuA reviewed:", audit["options"], "options. Median microseconds per sweep:", audit["median_us"])
    print("Key disagreements:", [r for r in audit["questions"] if r["keyed"] != r["nearest"]])
    baseline = subprocess.check_output([args.baseline_python.resolve(), "-Im", "verimath", "--version"],
                                       text=True).strip()
    result = dict(candidate=version("verimath"), baseline=baseline, extension_sha256=digest(Path(_native.__file__)),
                  aqua_train_sha256=SPLITS["train"], pyarrow=version("pyarrow"),
                  python=platform.python_version(), platform=platform.platform(), openr1=field, aqua=audit)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
