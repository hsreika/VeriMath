"""Compare scalar and worked-answer workloads across two installed VeriMath builds."""
import argparse
from importlib.metadata import version
import json
from pathlib import Path
import statistics
import subprocess
import sys

from run import adapter, checked_batch, corpus, stats


def measure():
    from verimath import Verifier
    rows = [(a, b, truth) for group, a, b, truth in corpus() if group in {"fraction", "polynomial"}] * 8
    pairs = [(a, b) for a, b, _ in rows]
    truth = [label for _, _, label in rows]
    read, grade, _ = adapter("verimath", True)
    verifier = Verifier(workers=4)
    serial = checked_batch(lambda: [grade(read(a), b) for a, b in pairs], truth, 201)
    batch = checked_batch(lambda: [r.equivalent for r in verifier.verify_batch(pairs)], truth, 201)
    completions = [(a, b, t) for group, a, b, t in corpus() if group == "completion"]
    worked = checked_batch(lambda: [grade(read(a), b) for a, b, _ in completions],
                           [t for _, _, t in completions], 201)
    completion_grader = Verifier(completion=True)
    controls = {text: completion_grader.verify("3", text).status for text in
                (r"Do not submit \boxed{3}.", r"2 \times \boxed{3}")}
    return dict(version=version("verimath"), pairs=len(pairs), serial=stats(serial), native_batch=stats(batch),
                completion_pair=stats(worked), extraction_controls=controls)


def compare():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    paths = [("baseline", str(args.baseline_python.absolute())), ("candidate", sys.executable)]
    runs = {name: [] for name, _ in paths}
    for i in range(8):
        for name, python in (paths if i % 2 == 0 else reversed(paths)):
            run = subprocess.check_output([python, __file__, "--worker"], timeout=90, text=True)
            runs[name].append(json.loads(run))
    medians = {name: {mode: statistics.median(r[mode]["median_us"] for r in results)
                      for mode in ("serial", "native_batch", "completion_pair")} for name, results in runs.items()}
    args.output.write_text(json.dumps(dict(median_us=medians, runs=runs), indent=2) + "\n", encoding="utf8")
    print(json.dumps(medians))


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        print(json.dumps(measure()))
    else:
        compare()
