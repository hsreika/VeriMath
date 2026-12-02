"""Check typed Hugging Face Dataset grades, disk caching and file-backed map timings."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from datasets import Dataset, Features, Value, disable_progress_bars, load_from_disk
from verimath import Verifier

from gsm8k import FILES, load_data


AQUA_REV = "33301c6a050c96af81f63cad5562cb5363e88971"
AQUA_SHA = "3bb85756cac23fe0b0aba0b9fd0567a73f075d5aa5511b8bd7499d1cd8dbb4d1"
FIELDS = ("status", "equivalent", "message", "side", "offset", "witness")


class ScalarMap:
    """Row-by-row baseline with a reusable verifier and a serializable callback."""
    def __init__(self):
        self.verifier = Verifier(extraction="gsm8k", workers=1)

    def __reduce__(self):
        return type(self), ()

    def __call__(self, key, answer):
        result = self.verifier.verify(key, answer)
        return {"verdict": {k: getattr(result, k) for k in FIELDS}}


def gsm8k(directory, work):
    from verimath.hf_datasets import grade_dataset

    data = load_data(directory)
    oracle = [truth for _, _, _, truth in data]
    Dataset.from_dict({"id": list(range(len(data))), "key": [a for a, _, _, _ in data],
                       "response": [b for _, b, _, _ in data]}).save_to_disk(work / "gsm8k")
    source = load_from_disk(work / "gsm8k")
    digest = json.loads(Path(__file__).with_name("stream-results.json").read_bytes())["methods"]["scalar"]["verdict_sha256"]
    verdict_type = {name: Value({"equivalent": "bool", "offset": "int64"}.get(name, "string")) for name in FIELDS}
    schema = Features({**source.features, "verdict": verdict_type})
    options = dict(expected="key", actual="response", extraction="gsm8k")
    def scalar(revision):
        return source.map(ScalarMap(), input_columns=["key", "response"], features=schema, load_from_cache_file=False)

    methods = {
        "scalar_map": scalar,
        "batched_1": lambda revision: grade_dataset(source, **options, workers=1, cache_revision=revision),
        "batched_4": lambda revision: grade_dataset(source, **options, workers=4, cache_revision=revision),
        "cached_1": lambda revision: grade_dataset(source, **options, workers=1),
    }
    samples = {name: [] for name in methods}
    # Populate the disk cache used by cached_1 regardless of trial order.
    warm = methods["cached_1"](None)
    cache_size = Path(warm.cache_files[0]["filename"]).stat().st_size
    del warm
    for trial in range(12):
        order = list(methods)
        shift = trial % len(order)
        for name in order[shift:] + order[:shift]:
            start = perf_counter_ns()
            graded = methods[name](str(trial))
            elapsed = (perf_counter_ns() - start) / 1e6
            rows = graded["verdict"][:]
            assert [r["equivalent"] for r in rows] == oracle
            assert graded["id"][:] == list(range(len(data)))
            h = hashlib.sha256()
            for r in rows:
                fields = [r[k] for k in ("status", "message", "side", "offset", "witness")]
                h.update(json.dumps(fields, separators=(",", ":")).encode() + b"\n")
            assert h.hexdigest() == digest
            if trial:
                samples[name].append(elapsed)
            del graded
    return dict(rows=len(data), statuses=Counter(r["status"] for r in rows), verdict_sha256=digest,
                input_files=FILES, output_arrow_bytes=cache_size,
                timings={k: dict(median_ms=median(v), p95_ms=max(v), samples_ms=v) for k, v in samples.items()})


def aqua(path, work):
    from verimath.hf_datasets import grade_dataset

    assert hashlib.sha256(path.read_bytes()).hexdigest() == AQUA_SHA
    source = Dataset.from_parquet(str(path), cache_dir=str(work / "aqua"))
    assert len(source) == 254
    options = dict(expected="correct", actual="rationale", choices="ABCDE", completion=True)
    graded = grade_dataset(source, **options)
    graded.save_to_disk(work / "saved")
    assert load_from_disk(work / "saved")[:] == graded[:]
    rotate = str.maketrans("ABCDE", "BCDEA")
    changed = source.add_column("rotated", [k.translate(rotate) for k in source["correct"]])
    controls = grade_dataset(changed, **{**options, "expected": "rotated"})
    marker = re.compile(r"(?i:\banswer(?:\s+is)?\s*:?\s*)\(?([A-E])\)?\.?\s*$")
    for original, control in zip(graded, controls, strict=True):
        verdict = original["verdict"]
        if verdict["equivalent"] is None:
            assert control["verdict"] == verdict
        else:
            label = marker.search(original["rationale"])
            assert label and label[1] == original["correct"] and verdict["equivalent"] is True
            assert control["verdict"]["equivalent"] is False
    return dict(dataset="deepmind/aqua_rat", config="raw", split="test", revision=AQUA_REV, sha256=AQUA_SHA,
                rows=len(graded), statuses=Counter(r["status"] for r in graded["verdict"]),
                controls=Counter(r["status"] for r in controls["verdict"]))


def cache_probe(path):
    # Use the very same import name and adapter file in both Python environments.
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "python" / "verimath"))
    from hf_datasets import grade_dataset

    graded = grade_dataset(load_from_disk(path))
    file = Path(graded.cache_files[0]["filename"])
    print(json.dumps(dict(engine=version("verimath"), file=file.name, mtime_ns=file.stat().st_mtime_ns,
                          status=graded[0]["verdict"]["status"])))


def main():
    disable_progress_bars()
    if sys.argv[1:2] == ["--probe"]:
        return cache_probe(sys.argv[2])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gsm8k_directory", type=Path)
    parser.add_argument("aqua_test_parquet", type=Path)
    parser.add_argument("--public-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        numeric = gsm8k(args.gsm8k_directory, work)
        choices = aqua(args.aqua_test_parquet, work)
        path = work / "version-probe"
        Dataset.from_dict({"expected": ["x^2-1"], "actual": ["(x-1)(x+1)"]}).save_to_disk(path)
        engines = [str(args.public_python.resolve()), sys.executable, sys.executable]
        probes = [json.loads(subprocess.check_output([exe, "-X", "utf8", __file__, "--probe", str(path)],
                             text=True, env={**os.environ, "HF_DATASETS_DISABLE_PROGRESS_BARS": "1"})) for exe in engines]
        old, new, repeated = probes
        assert old["engine"] == "0.1.0rc33" and old["status"] != "equivalent"
        assert new["status"] == "equivalent" and old["file"] != new["file"] and new == repeated
    result = dict(python=platform.python_version(), os=platform.platform(),
                  packages={k: version(k) for k in ("datasets", "pyarrow", "verimath")},
                  gsm8k=numeric, aqua=choices, cache_probes=probes)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print("GSM8K:", numeric["rows"], "original answers,", dict(numeric["statuses"]))
    for name, t in numeric["timings"].items():
        print(f"{name}: {t['median_ms']:.2f} ms median, {t['p95_ms']:.2f} ms p95")
    print("AQuA:", dict(choices["statuses"]), "rotated keys:", dict(choices["controls"]))
    print("Cached polynomial grade:", old["engine"], old["status"], "->", new["engine"], new["status"])


if __name__ == "__main__":
    main()
