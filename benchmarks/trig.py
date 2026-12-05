"""Compare four installed engines on exact real angles under a common LaTeX workload."""
import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
import random
import statistics
import subprocess
import sys
from time import perf_counter_ns

from run import peak_memory, stats


def corpus():
    import sympy as sp

    # Rotate the unit vector by 45° - 30°. Generate labels without asking a
    # trigonometric evaluator for sine, cosine or tangent at the target angle.
    a = (sp.sqrt(6) + sp.sqrt(2)) / 4
    b = (sp.sqrt(6) - sp.sqrt(2)) / 4
    x, y = sp.S.One, sp.S.Zero
    rows = []
    for step in range(24):
        for name, value in (("sin", y), ("cos", x), ("tan", sp.radsimp(y / x) if x else None)):
            if value is None:  # Poles have no Boolean correctness label.
                continue
            answer = rf"\{name}(\frac{{{step}\pi}}{{12}})"
            for equal in (True, False):
                key = value if equal else value + sp.Rational(1, 101)
                rows.append((sp.latex(sp.expand(key)), answer, equal))
        x, y = sp.expand(x*a - y*b), sp.expand(x*b + y*a)
    assert (x, y) == (1, 0) and len(rows) == 140
    random.Random(1729).shuffle(rows)
    return rows


def comparator(engine):
    if engine == "verimath":
        from verimath import Verifier
        verifier = Verifier(workers=1, cache_size=0)
        return lambda a, b: verifier.verify(a, b).equivalent
    if engine == "math-verify":
        from math_verify import LatexExtractionConfig, parse, verify
        def read(text):
            return parse("$" + text + "$", extraction_config=[LatexExtractionConfig()],
                         fallback_mode="no_fallback", parsing_timeout=None, raise_on_error=True)
        def compare(a, b):
            left, right = read(a), read(b)
            return verify(left, right, timeout_seconds=None, raise_on_error=True) if left and right else None
        return compare
    if engine == "mathhook":
        from mathhook import parse
        def compare(a, b):
            d = (parse(a) - parse(b)).expand().simplify()
            if d.is_zero():
                return True
            if d.is_positive_number() or d.is_negative_number():
                return False
            return None
        return compare
    if engine == "sympy":
        import sympy as sp
        from sympy.parsing.latex import parse_latex
        def read(text):
            return parse_latex(text.replace(r"\pi", "z"), backend="lark").subs(sp.Symbol("z"), sp.pi)
        return lambda a, b: sp.simplify(read(a) - read(b)).is_zero
    raise ValueError(engine)


def worker(engine, rows, rounds, grade=None):
    if grade is None:
        grade = comparator(engine)
    times, sweeps = [], []
    counts = None
    for trial in range(rounds + 1):
        current = Counter()
        begin = perf_counter_ns()
        for a, b, truth in rows:
            start = perf_counter_ns()
            try:
                decision = grade(a, b)
                label = ("abstained" if decision is None else "correct" if decision == truth
                         else "false_acceptance" if decision else "false_rejection")
            except Exception as exc:
                label = "error_" + type(exc).__name__
            elapsed = perf_counter_ns() - start
            if trial:
                times.append(elapsed)
            current[label] += 1
        sweep = perf_counter_ns() - begin
        if trial:
            assert current == counts
            sweeps.append(sweep)
        counts = current
    return dict(outcomes=counts, version=version(engine), per_pair=stats(times),
                pairs_per_second=round(len(rows)*1e9/statistics.median(sweeps), 1), peak_rss_mib=peak_memory())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker")
    parser.add_argument("--baseline-python", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.worker:
        print(json.dumps(worker(args.worker, json.load(sys.stdin), args.rounds)))
        return
    if not (args.baseline_python and args.output):
        parser.error("provide --baseline-python and --output")
    data = json.dumps(corpus()).encode()
    engines = {"stable": "verimath", "development": "verimath", "math-verify": "math-verify",
               "mathhook": "mathhook", "sympy": "sympy"}
    runs = {}
    for name, package in engines.items():
        python = args.baseline_python if name == "stable" else sys.executable
        output = subprocess.check_output([python, __file__, "--worker", package,
                                          "--rounds", str(args.rounds)], input=data, timeout=600)
        runs[name] = json.loads(output)
        print(name, runs[name]["outcomes"], flush=True)
    assert runs["development"]["outcomes"] == {"correct": 140}
    from verimath import _native
    report = dict(rows=140, equal=70, unequal=70, rounds=args.rounds, corpus_sha256=sha256(data).hexdigest(),
                  native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  platform=platform.platform(), cpu=platform.processor(), python=platform.python_version(),
                  dependencies={p: version(p) for p in ("latex2sympy2-extended", "lark", "psutil")}, runs=runs)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
