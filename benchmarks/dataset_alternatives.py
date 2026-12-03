"""Check alternative answer columns on DROP annotations and unedited OpenR1 replies."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from datasets import Dataset, disable_progress_bars, load_from_disk


def public_adapter():
    assert version("verimath") == "0.1.0rc33"
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "python" / "verimath"))
    from hf_datasets import grade_dataset
    return grade_dataset


def check_selection(grade):
    cases = [
        (["22", "94"], "94", 2, "equivalent"),
        (["22", "94"], "95", 1, "not_equivalent"),
        (["0", "x<1"], "1", 2, "inconclusive"),
        (["1", "x/x"], "1", 2, "unsupported_expression"),
        (["1", "2"], "1+", 1, "parse_failure"),
        (["1", "2"], "1" * 33, 1, "resource_limit_exceeded"),
    ]
    source = Dataset.from_dict({"keys": [c[0] for c in cases], "answer": [c[1] for c in cases]})
    result = grade(source, expected="keys", actual="answer", alternatives=True, input_bytes=32)
    rows = result["verdict"][:]
    assert [(r["reference_index"], r["status"]) for r in rows] == [c[2:] for c in cases]
    assert rows[3]["side"] == "expected" and rows[4]["side"] == rows[5]["side"] == "actual"


def measure(work, grade):
    engine_version = version("verimath")
    assert engine_version
    source = load_from_disk(work / "drop")
    rows = source[:]
    oracle = []
    for keys, answer in zip(rows["keys"], rows["answer"], strict=True):
        match = next((i for i, k in enumerate(keys, 1) if Fraction(k) == Fraction(answer)), None)
        oracle.append((match or 1, match is not None))
    primary = [Fraction(k) == Fraction(a) for k, a in zip(rows["primary"], rows["answer"], strict=True)]
    options = dict(expected="keys", actual="answer", alternatives=True)
    modes = {
        "primary": lambda rev: grade(source, expected="primary", actual="answer", cache_revision=rev),
        "alternatives": lambda rev: grade(source, **options, cache_revision=rev),
        "cached_alternatives": lambda _: grade(source, **options),
    }
    warm = modes["cached_alternatives"](None)
    cache = Path(warm.cache_files[0]["filename"])
    saved_mtime = cache.stat().st_mtime_ns
    del warm
    samples = {name: [] for name in modes}
    hashes = {}
    for trial in range(12):
        names = list(modes)
        shift = trial % len(names)
        for name in names[shift:] + names[:shift]:
            start = perf_counter_ns()
            graded = modes[name](str(trial))
            elapsed = (perf_counter_ns() - start) / 1e6
            if name == "cached_alternatives":
                assert Path(graded.cache_files[0]["filename"]) == cache and cache.stat().st_mtime_ns == saved_mtime
            assert graded["id"][:] == rows["id"]
            verdicts = graded["verdict"][:]
            if name == "primary":
                assert [r["equivalent"] for r in verdicts] == primary
            else:
                assert [(r["reference_index"], r["equivalent"]) for r in verdicts] == oracle
            checksum = sha256(json.dumps(verdicts, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
            assert hashes.setdefault(name, checksum) == checksum
            if trial:
                samples[name].append(elapsed)
            del graded
    assert hashes["alternatives"] == hashes["cached_alternatives"]
    box = load_from_disk(work / "box")
    verdicts = grade(box, **options, completion=True)["verdict"][:]
    assert [(v["reference_index"], v["equivalent"]) for v in verdicts] == [(1, True), (2, True)]
    check_selection(grade)
    assert version("verimath") == engine_version
    return dict(version=engine_version, rows=len(source), primary_matches=sum(primary),
                matches_by_index=dict(Counter(i for i, equal in oracle if equal)), verdict_sha256=hashes,
                box_verdicts=verdicts, timings={k: dict(median_ms=median(v), trials_ms=v) for k,v in samples.items()})


def main():
    disable_progress_bars()
    if sys.argv[1:] == ["--check-public"]:
        check_selection(public_adapter())
        print("RC33 standalone adapter passed six reference-selection checks")
        return
    if sys.argv[1:2] == ["--public-worker"]:
        print(json.dumps(measure(Path(sys.argv[2]), public_adapter())))
        return
    import pyarrow.parquet as pq
    from accepted_answers import BOX_ID, DROP_SHA, box_answers, numeric_rows
    from verimath.hf_datasets import grade_dataset
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("drop_dev", type=Path)
    parser.add_argument("openr1_shard0", type=Path)
    parser.add_argument("--public-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    drop, _ = numeric_rows(args.drop_dev)
    box = box_answers(args.openr1_shard0)
    replies, = pq.read_table(args.openr1_shard0, columns=["generations"],
                             filters=[("uuid", "=", BOX_ID)])["generations"].to_pylist()
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        Dataset.from_dict({"id": [q for _, q, _ in drop], "keys": [v[:-1] for _, _, v in drop],
                           "primary": [v[0] for _, _, v in drop], "answer": [v[-1] for _, _, v in drop]}
                          ).save_to_disk(work / "drop")
        Dataset.from_dict({"keys": [list(map(str, box["areas_cm2"]))] * len(replies),
                           "answer": replies}).save_to_disk(work / "box")
        old = json.loads(subprocess.check_output([str(args.public_python.resolve()), __file__, "--public-worker", tmp]))
        new = measure(work, grade_dataset)
    assert old["verdict_sha256"] == new["verdict_sha256"] and old["box_verdicts"] == new["box_verdicts"]
    report = dict(platform=platform.platform(), processor=platform.processor(), python=platform.python_version(),
                  datasets=version("datasets"), pyarrow=version("pyarrow"), drop_sha256=DROP_SHA,
                  openr1=box, runs=[old, new])
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for run in report["runs"]:
        print(run["version"], run["rows"], "DROP rows;", run["primary_matches"], "first-key matches;",
              sum(run["matches_by_index"].values()), "matches across all keys")
        print("Median ms:", {k: round(t["median_ms"], 2) for k,t in run["timings"].items()})
    print("Both wheels accepted the two original box-area answers at reference positions 1 and 2")


if __name__ == "__main__":
    main()
