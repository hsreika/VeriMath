"""Independently check development changes and time a balanced exact-radical workload."""
import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from time import perf_counter_ns
from statistics import median


def review(path):
    import sympy as sp
    from radicals import algebraically_equal, exact_latex, final_box

    def exact(text):
        value = exact_latex(text, allow_pi=True)
        if value is not None:
            return value
        # Lark can return an ambiguous tree for consecutive implicit products.
        # This complete spelling is the product (p/q) * sqrt(d) * pi.
        product = re.fullmatch(r"\\(?:dfrac|tfrac|frac)\{(-?[0-9]{1,6})\}\{([1-9][0-9]{0,5})\}"
                               r"\s*\\sqrt\{([0-9]{1,6})\}\s*\\pi", text.strip())
        if product:
            p, q, d = map(int, product.groups())
            return sp.Rational(p, q) * sp.sqrt(d) * sp.pi
        return None

    outcomes = Counter()
    records = []
    for line in path.read_bytes().splitlines():
        row = json.loads(line)
        key, value = row["key"].strip(), final_box(row["actual"])
        if value is None:
            raise ValueError(f"No independently identifiable final box at {row['shard']}/{row['row']}")
        reference, submission = exact(key), exact(value)
        if reference is None or submission is None:
            raise ValueError(f"Independent parser abstained at {row['shard']}/{row['row']}/{row['generation']}")
        label = algebraically_equal(reference, submission)
        verdict = "equivalent" if label else "not_equivalent"
        assert row["after"] == verdict, (row["shard"], row["row"], row["generation"], verdict)
        outcomes[verdict] += 1
        records.append([row["shard"], row["row"], row["generation"], verdict])
    return dict(outcomes=outcomes, reviewed_verdicts_sha256=sha256(json.dumps(records).encode()).hexdigest())


def measure(engine):
    from run import peak_memory
    if engine == "verimath":
        from verimath import Verifier
        grade = Verifier(workers=1).verify
        def decide(a, b):
            return grade(a, b).equivalent
    else:
        from math_verify import LatexExtractionConfig, parse, verify
        options = [LatexExtractionConfig()]
        def decide(a, b):
            aa, bb = [parse("$" + t + "$", extraction_config=options, fallback_mode="no_fallback",
                            parsing_timeout=None) for t in (a, b)]
            return bool(verify(aa, bb, timeout_seconds=None, raise_on_error=True)) if aa and bb else None

    # Squaring positive operands gives (n^2*d)/4 in the equal case.
    # The unequal partner is larger by exactly 1/101.
    cases = []
    for d in (2, 3, 5, 6, 7, 10, 11, 13):
        for n in (1, 3):
            key = rf"\frac{{{n}}}{{2}}\sqrt{{{d}}}"
            value = rf"\frac{{\sqrt{{{4*n*n*d}}}}}{{4}}"
            cases.extend([(key, value, True), (key, value + r"+\frac{1}{101}", False)])
    def sweep():
        return [decide(a, b) for a, b, _ in cases]
    results = sweep()
    times = []
    for _ in range(21):
        start = perf_counter_ns()
        observed = sweep()
        times.append((perf_counter_ns() - start) / 1e6)
        assert observed == results
    labels = [c[2] for c in cases]
    return dict(version=version(engine), pairs=len(cases), false_accepts=sum(r is True and not l for r,l in zip(results,labels)),
                false_rejects=sum(r is False and l for r,l in zip(results,labels)), abstentions=results.count(None),
                median_ms=median(times), p95_ms=sorted(times)[19], pairs_per_second=1000*len(cases)/median(times),
                peak_process_mib=peak_memory(), sweep_ms=times)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("review_jsonl", type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = dict(oracle=review(args.review_jsonl), python=platform.python_version(), platform=platform.platform(),
                  oracle_versions={p: version(p) for p in ("sympy", "lark")})
    for name, python, engine in (("published", args.baseline_python, "verimath"), ("source", sys.executable, "verimath"),
                                 ("math_verify", sys.executable, "math-verify")):
        report[name] = json.loads(subprocess.check_output([python, __file__, "--worker", engine]))
    args.output.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    print(report["oracle"])


if __name__ == "__main__":
    if sys.argv[1:2] == ["--worker"]:
        print(json.dumps(measure(sys.argv[2])))
    else:
        main()
