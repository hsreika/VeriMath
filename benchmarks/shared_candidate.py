"""Compare installed wheels on long OpenR1 responses and short DROP annotations."""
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
from time import perf_counter_ns

from accepted_answers import BOX_ID, DROP_SHA, box_answers, numeric_rows
from verimath.trl import make_reward_from_columns


def replay(directory, *, prepare_once=False):
    from gsm8k import load_data
    from verimath import Verifier
    from verimath._references import grade_references

    verifier = Verifier(extraction="gsm8k", workers=1)
    digest = sha256()
    statuses = Counter()
    last_reference = None
    prepared = None
    for reference, actual, _, truth in load_data(directory):
        if prepare_once:
            if reference != last_reference:
                prepared = verifier.prepare_any(["#### -999999999", reference])
                last_reference = reference
            index, verdict = prepared.verify(actual)
        else:
            index, verdict = grade_references(verifier, ["#### -999999999", reference], actual)
        assert verdict.equivalent is truth
        if truth:
            assert index == 2
        row = [index, verdict.status, verdict.equivalent, verdict.message,
               verdict.side, verdict.offset, verdict.witness]
        digest.update((json.dumps(row) + "\n").encode())
        statuses[verdict.status] += 1
    return dict(verdict_sha256=digest.hexdigest(), statuses=dict(statuses))


def measure(data):
    grade = make_reward_from_columns(workers=1)
    workloads = {}
    for count in (1, 2, 8, 32, 64):
        keys = [str(1000 + i) for i in range(count - 2)] + ["22", "94"][:min(count, 2)]
        answers = data["replies"] * 32
        workloads[str(count)] = answers, [keys] * len(answers), [1., float(count > 1)] * 32
    values = data["annotations"]
    workloads["DROP"] = ([v[-1] for v in values], [v[:-1] for v in values],
                         [float(Fraction(v[-1]) in map(Fraction, v[:-1])) for v in values])
    timings = {k: [] for k in workloads}
    for turn in range(5):
        for label in (workloads if turn % 2 == 0 else reversed(workloads)):
            answers, keys, expected = workloads[label]
            start = perf_counter_ns()
            scores = grade(answers, keys)
            elapsed = (perf_counter_ns() - start) / 1e6
            assert scores == expected, label
            if turn:
                timings[label].append(elapsed)
    return dict(version=version("verimath"), python=platform.python_version(), milliseconds=timings,
                drop_matches=int(sum(workloads["DROP"][2])),
                drop_reward_sha256=sha256(bytes(map(int, workloads["DROP"][2]))).hexdigest())


def check_prepared_annotations(rows):
    from verimath import Verifier

    verifier = Verifier(workers=1)
    matches = Counter()
    for _, question, annotations in rows:
        actual = Fraction(annotations[-1])
        first = next((i for i, value in enumerate(annotations[:-1], 1) if Fraction(value) == actual), None)
        index, result = verifier.prepare_any(annotations[:-1]).verify(annotations[-1])
        assert (index, result.equivalent) == (first or 1, first is not None), question
        if first is not None:
            matches[first] += 1
    return dict(rows=len(rows), matches_by_reference=dict(sorted(matches.items())), differences=len(rows)-sum(matches.values()))


def main():
    if sys.argv[1:] == ["--measure"]:
        print(json.dumps(measure(json.load(sys.stdin))))
        return
    if len(sys.argv) == 3 and sys.argv[1] in ("--replay", "--replay-prepared"):
        print(json.dumps(replay(Path(sys.argv[2]), prepare_once=sys.argv[1] == "--replay-prepared")))
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("drop_dev", type=Path)
    parser.add_argument("openr1_shard0", type=Path)
    parser.add_argument("gsm8k_directory", type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--prepared-replay", action="store_true",
                        help="use the candidate wheel's public prepared answer list for GSM8K")
    args = parser.parse_args()
    import pyarrow.parquet as pq

    box = box_answers(args.openr1_shard0)
    sample, = pq.read_table(args.openr1_shard0, columns=["generations"],
                            filters=[("uuid", "=", BOX_ID)]).to_pylist()
    replies = sample["generations"]
    rows, _ = numeric_rows(args.drop_dev)
    payload = json.dumps(dict(replies=replies, annotations=[v for _, _, v in rows]))
    report = dict(platform=platform.platform(), processor=platform.processor(), openr1=box,
                  response_bytes=[len(s.encode()) for s in replies], responses_per_batch=64,
                  drop_sha256=DROP_SHA, drop_rows=len(rows), measurements={})
    for build, executable in [("baseline", args.baseline_python), ("candidate", sys.executable),
                              ("candidate", sys.executable), ("baseline", args.baseline_python)]:
        measured = json.loads(subprocess.check_output(
            [executable, __file__, "--measure"], input=payload, text=True, encoding="utf-8"))
        trials = measured.pop("milliseconds")
        result = report["measurements"].setdefault(build, dict(**measured, trials_ms={}))
        for label, times in trials.items():
            result["trials_ms"].setdefault(label, []).extend(times)
    first, second = report["measurements"].values()
    assert first["python"] == second["python"] and first["drop_reward_sha256"] == second["drop_reward_sha256"]
    print("Build             1 key   2 keys   8 keys  32 keys  64 keys   DROP")
    print("                  microseconds per OpenR1 response           ms/batch")
    for result in report["measurements"].values():
        medians = {k: median(v) for k, v in result["trials_ms"].items()}
        result["median_batch_ms"] = medians
        print(f"{result['version']:14s}", *(f"{medians[str(n)] * 1000 / 64:8.2f}" for n in (1, 2, 8, 32, 64)),
              f"{medians['DROP']:7.2f}")
    print(f"Both wheels agreed with exact fractions on {len(rows):,} DROP rows.")
    modes = ["--replay", "--replay-prepared" if args.prepared_replay else "--replay"]
    replays = [json.loads(subprocess.check_output([exe, __file__, mode, args.gsm8k_directory]))
               for exe, mode in zip([args.baseline_python, sys.executable], modes)]
    assert replays[0] == replays[1]
    report["gsm8k"] = replays[0]
    report["gsm8k_replays"] = modes
    print("Matching GSM8K verdicts and reference indices:", sum(replays[0]["statuses"].values()))
    if args.prepared_replay:
        report["prepared_drop"] = check_prepared_annotations(rows)
        print("DROP matches by reference position:", report["prepared_drop"]["matches_by_reference"])
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
