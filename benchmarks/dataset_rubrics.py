"""Check per-question Dataset grading against the CLI and time fresh and cached Arrow maps."""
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
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from datasets import Dataset, disable_progress_bars, load_from_disk

ROOT = Path(__file__).resolve().parents[1]
RULES = ("answer_type", "variable", "unit", "require_unit", "abs_tol", "choices", "extraction", "completion")


def check(rows, grade_dataset, folder, *, completion, timed):
    columns = {k: [r.get(k) for r in rows] for k in sorted({k for row in rows for k in row})}
    mapping = {name: name for name in RULES if name in columns}
    Dataset.from_dict(columns).save_to_disk(folder)
    source = load_from_disk(folder)
    payload = b"".join(json.dumps(row, ensure_ascii=False, sort_keys=True).encode() + b"\n" for row in rows)
    cmd = [sys.executable, "-m", "verimath", "batch", *(["--completion"] if completion else [])]
    proc = subprocess.run(cmd, input=payload, capture_output=True, check=True)
    expected = []
    for original, line in zip(rows, proc.stdout.splitlines(), strict=True):
        record = json.loads(line)
        assert record["id"] == original["id"]
        v = record["result"]
        equiv = {"equivalent": True, "not_equivalent": False}.get(v["status"])
        if "expected_decision" in original:
            assert equiv is {"equivalent": True, "not_equivalent": False, "review": None}[original["expected_decision"]]
            if equiv is None:
                assert v["side"] != "expected" and v["status"] in ("inconclusive", "parse_failure", "unsupported_expression")
        elif equiv is not None:
            assert equiv == original["label"]
        expected.append({**v, "equivalent": equiv})

    fixed = list(grade_dataset(source, completion=completion)["verdict"])
    settings = dict(completion=completion, rubric_columns=mapping, batch_size=128, workers=1)
    fresh_ms, cached_ms = [], []
    for trial in range(12 if timed else 1):
        start = perf_counter_ns()
        graded = grade_dataset(source, **settings, cache_revision=str(trial))
        saved = perf_counter_ns()
        assert list(graded["verdict"]) == expected and list(graded["id"]) == columns["id"]
        cache = Path(graded.cache_files[0]["filename"])
        mtime = cache.stat().st_mtime_ns
        start_hit = perf_counter_ns()
        hit = grade_dataset(source, **settings, cache_revision=str(trial))
        end_hit = perf_counter_ns()
        assert hit.cache_files == graded.cache_files and cache.stat().st_mtime_ns == mtime
        assert list(hit["verdict"]) == expected
        if trial:
            fresh_ms.append((saved - start) / 1e6)
            cached_ms.append((end_hit - start_hit) / 1e6)
    decisions = {True: "credit", False: "reject", None: "review"}
    transitions = Counter((decisions[a["equivalent"]], decisions[b["equivalent"]])
                          for a, b in zip(fixed, expected, strict=True))
    report = {"rows": len(rows), "input_sha256": hashlib.sha256(payload).hexdigest(),
              "rule_columns": mapping, "statuses": dict(Counter(v["status"] for v in expected)),
              "fixed_statuses": dict(Counter(v["status"] for v in fixed)),
              "fixed_to_mapped": {before: {after: transitions[before, after] for after in decisions.values()}
                                  for before in decisions.values()},
              "changed_decisions": sum(count for (before, after), count in transitions.items() if before != after),
              "cli_verdict_sha256": hashlib.sha256(json.dumps(expected, sort_keys=True).encode()).hexdigest()}
    if timed:
        report["timings_ms"] = {name: {"samples": samples, "median": median(samples), "p95": max(samples)}
                                for name, samples in (("fresh", fresh_ms), ("cached", cached_ms))}
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--shards", nargs=2, type=Path, help="also replay reviewed OpenR1 train shards 0 and 1")
    parser.add_argument("--standalone", action="store_true", help="use the checkout's adapter with the installed wheel")
    parser.add_argument("--examples", type=Path, default=ROOT / "examples/grading-rubrics.jsonl")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.standalone:
        sys.path.insert(1, str(ROOT / "python/verimath"))
        from hf_datasets import grade_dataset
    else:
        from verimath.hf_datasets import grade_dataset
    disable_progress_bars()
    report = dict(engine=version("verimath"), standalone=args.standalone, datasets=version("datasets"),
                  pyarrow=version("pyarrow"), python=platform.python_version(), platform=platform.platform(),
                  processor=platform.processor())
    with TemporaryDirectory() as temp:
        rows = [json.loads(line) for line in args.examples.read_text(encoding="utf8").splitlines()]
        report["examples"] = check(rows, grade_dataset, Path(temp)/"examples", completion=False, timed=False)
        if args.shards:
            from mixed_rewards import records
            from openr1_choices import SHARDS

            report["shard_sha256"] = SHARDS
            report["openr1"] = check(records(args.shards), grade_dataset, Path(temp)/"field", completion=True, timed=True)
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    for name in ("examples", "openr1"):
        if name in report:
            entry = report[name]
            print(f"{name}: {entry['rows']} complete CLI verdicts reproduced; "
                  f"{entry['changed_decisions']} decisions differ from the single-rule map")
            for method, stats in entry.get("timings_ms", {}).items():
                print(f"{method} map: {stats['median']:.2f} ms median, {stats['p95']:.2f} ms p95")


if __name__ == "__main__":
    main()
