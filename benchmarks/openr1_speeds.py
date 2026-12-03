"""Replay five independently solved speed questions using the public and source engines."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from timeit import repeat


# Kilometres per hour, calculated from the questions in metric-speeds.md.
KEYS = {1149: "72", 2069: "68/3", 2592: "40", 3449: "9", 8050: "13"}


def measure(rows):
    from verimath import Verifier, _native

    result = {"version": version("verimath"),
              "native_sha256": hashlib.sha256(Path(_native.__file__).read_bytes()).hexdigest()}
    for name, options in [("default", {}), ("speed", {"unit": "km/h"}),
                          ("label_required", {"unit": "km/h", "require_unit": True})]:
        try:
            verifier = Verifier(completion=True, workers=1, **options)
        except ValueError as exc:
            if options.get("unit") != "km/h" or str(exc) != "unknown declared unit":
                raise
            result[name] = {"configuration_error": str(exc)}
            continue

        def grade():
            return [verifier.verify(row["key"], row["text"]).status for row in rows]

        statuses = grade()
        times = [value * 1000 / 20 for value in repeat(grade, repeat=11, number=20)]
        assert grade() == statuses
        nearby = [verifier.verify(f'({r["key"]}) + 1', r["text"]).status for r in rows]
        result[name] = dict(statuses=statuses, nearby=nearby, sweep_ms=times, median_ms=median(times))
    return result


def main():
    from openr1_full import source

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path, help="all/train shard zero")
    parser.add_argument("--baseline-python", type=Path, required=True, help="Python with PyPI verimath==0.1.0")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    with args.shard.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if digest != manifest["shards"][0]["sha256"]:
        raise ValueError("Expected the pinned all/train shard zero")
    rows = [dict(row=n, generation=g, key=KEYS[n], text=text)
            for n, record in enumerate(source(args.shard, ["generations"])) if n in KEYS
            for g, text in enumerate(record["generations"])]
    assert len(rows) == 10
    report = dict(revision=manifest["revision"], shard=0, shard_sha256=digest,
                  python=platform.python_version(), platform=platform.platform(), pyarrow=version("pyarrow"),
                  cases=[{k: row[k] for k in ("row", "generation", "key")} for row in rows])
    for label, exe in [("public", args.baseline_python), ("source", sys.executable)]:
        result = json.loads(subprocess.check_output([exe, "-I", __file__, "--worker"],
                                                    input=json.dumps(rows).encode()))
        report[label] = result
        for mode in ("default", "speed", "label_required"):
            data = result[mode]
            if "statuses" in data:
                print(label, mode, dict(Counter(data["statuses"])), f'{data["median_ms"]:.3f} ms/sweep')
            else:
                print(label, mode, data["configuration_error"])
    public, candidate = report["public"], report["source"]
    assert public["version"] == "0.1.0" and "configuration_error" in public["speed"]
    assert public["default"]["statuses"] == candidate["default"]["statuses"]
    assert candidate["speed"]["statuses"] == ["equivalent"] * len(rows)
    assert candidate["speed"]["nearby"] == ["not_equivalent"] * len(rows)
    for row, status, nearby in zip(rows, candidate["label_required"]["statuses"],
                                   candidate["label_required"]["nearby"], strict=True):
        if (row["row"], row["generation"]) == (1149, 1):
            assert status not in {"equivalent", "not_equivalent"} and nearby == status
        else:
            assert status == "equivalent" and nearby == "not_equivalent"
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        print(json.dumps(measure(json.load(sys.stdin))))
    else:
        main()
