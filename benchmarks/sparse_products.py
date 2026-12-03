"""Time exact polynomial products and compare verdicts from two installed builds."""

import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from math import ceil
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from time import perf_counter_ns


# Repeats per sample, then two algebraically identical expressions.
CASES = {
    "fraction": (128, "1/2", "0.5"),
    "quadratic": (128, "x^2-9", "(x-3)*(x+3)"),
    "sparse_32": (32, "x^32-1", "(x^16-1)*(x^16+1)"),
    "sparse_128": (8, "x^128", "x^64*x^64"),
    "dense_32": (16, "(x+1)^32", "(1+x)^32"),
}
SWEEPS = 7


def sample(source):
    from kas_comparisons import cases
    from verimath import Verifier, _native

    rows = list(cases(source))
    graders = {v: Verifier(variable=v, cache_size=0) for v in {r[-1] for r in rows}}
    grader = Verifier(degree=128, cache_size=0)
    timings = {}

    def sweep_kas():
        return [graders[v].verify(key, actual) for _, _, key, actual, _, v in rows]

    field = sweep_kas()
    signatures = [(r.status, r.message, r.side, r.offset, r.witness) for r in field]
    counts = Counter(r.status for r in field)
    disagreements = [r[:2] for r, grade in zip(rows, field, strict=True)
                     if grade.equivalent is not None and grade.equivalent != r[4]]

    def measure(name, sweep, check):
        check(sweep())
        samples = []
        for _ in range(SWEEPS):
            start = perf_counter_ns()
            results = sweep()
            samples.append(perf_counter_ns() - start)
            check(results)
        timings[name] = samples

    def check_field(results):
        assert [(r.status, r.message, r.side, r.offset, r.witness) for r in results] == signatures

    measure("kas_144", sweep_kas, check_field)
    checked_work = {}
    for name, (repeats, key, actual) in CASES.items():
        # Verify the known identity and a one-term error before timing.
        assert grader.verify(key, actual).equivalent is True
        assert grader.verify(key + "+1", actual).equivalent is False
        lo, hi = 0, 100_000
        while lo < hi:
            mid = (lo + hi) // 2
            result = Verifier(degree=128, cache_size=0, work=mid).verify(key, actual)
            if result.equivalent is True:
                hi = mid
            else:
                assert result.status == "resource_limit_exceeded"
                lo = mid + 1
        checked_work[name] = lo

        def sweep():
            return [grader.verify(key, actual) for _ in range(repeats)]

        def check(results):
            assert all(r.equivalent is True for r in results)

        measure(name, sweep, check)

    print(json.dumps(dict(
        build=version("verimath"), extension_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
        python=platform.python_version(), kas_sha256=sha256(source.read_bytes()).hexdigest(),
        kas_verdict_sha256=sha256(json.dumps(signatures).encode()).hexdigest(),
        kas_statuses=counts, kas_label_disagreements=disagreements, minimum_work=checked_work,
        elapsed_ns=timings,
    )))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kas_source", type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--candidate-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    engines = [exe.resolve() for exe in (args.baseline_python, args.candidate_python)]
    samples = [{}, {}]
    headers = [{}, {}]
    # Reverse the order in successive pairs of fresh processes for a total of four per build.
    for index in [0, 1, 1, 0] * 2:
        output = subprocess.check_output(
            [engines[index], "-E", "-c",
             "import sys; from pathlib import Path; from sparse_products import sample; sample(Path(sys.argv[1]))",
             str(args.kas_source.resolve())], cwd=Path(__file__).resolve().parent,
        )
        report = json.loads(output)
        for name, values in report.pop("elapsed_ns").items():
            samples[index].setdefault(name, []).extend(values)
        if headers[index]:
            assert report == headers[index]
        headers[index] = report
    for field in ("python", "kas_sha256", "kas_verdict_sha256", "minimum_work"):
        assert headers[0][field] == headers[1][field], field
    assert headers[0]["extension_sha256"] != headers[1]["extension_sha256"]
    timings = {}
    for name in samples[0]:
        repetitions = 1 if name == "kas_144" else CASES[name][0]
        per_build = []
        for run in samples:
            times = sorted(run[name])
            per_build.append(dict(median_us=median(times) / repetitions / 1000,
                                  p95_us=times[ceil(.95 * len(times)) - 1] / repetitions / 1000,
                                  sweep_ns=run[name]))
        timings[name] = dict(calls_per_sample=repetitions, baseline=per_build[0], candidate=per_build[1])
        print(f"{name:12s} {per_build[0]['median_us']:9.2f} -> {per_build[1]['median_us']:9.2f} us")
    print("KAS outcomes:", headers[1]["kas_statuses"], "label disagreements:", headers[1]["kas_label_disagreements"])
    print("Minimum accepted work budgets:", headers[1]["minimum_work"])
    result = dict(platform=platform.platform(), cpu=platform.processor(),
                  builds=headers, timings=timings)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
