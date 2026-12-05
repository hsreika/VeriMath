"""Isolated end-to-end benchmarks. All input expressions below are authored fixtures."""
import argparse
import collections
import functools
import hashlib
import json
import logging
from measurements import nearest_rank, new_run
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tracemalloc
from importlib.metadata import PackageNotFoundError, version
from pathlib import Path
from time import perf_counter_ns as now
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ("verimath", "math-verify", "mathhook", "sympy", "fraction", "texform")


def contract_report():
    """Compare the installed verifier with the checkout's labelled public fixtures."""
    from verimath import Verifier

    @functools.lru_cache(maxsize=32)
    def grader(**options):
        return Verifier(**options)

    def fixture_checks(name, rows):
        for index, row in enumerate(rows):
            settings = {"choices": row["choices"]} if "choices" in row else {}
            if name == "contract":
                labels = [("completion" if row["completion"] else "strict", row["status"])]
            else:
                labels = [(mode, row[mode]) for mode in ("completion", "final_line")]
            for mode, label in labels:
                result = grader(extraction=mode, **settings).verify(row["expected"], row["actual"])
                actual = result.status if name == "contract" else result.equivalent
                yield row.get("id", index), mode, label, actual, result.status, result.equivalent

    def rubric_checks(rows):
        for row in rows:
            options = {k: row[k] for k in ("extraction", "choices", "answer_type", "unit",
                                           "require_unit", "variable", "abs_tol") if k in row}
            mode = options.get("extraction", "strict")
            try:
                verifier = grader(**options)
            except (ValueError, TypeError):
                # An older installed version may not implement a rubric in this checkout.
                yield row["id"], mode, row["expected_decision"], "invalid_rubric", "invalid_rubric", "error"
                continue
            result = verifier.verify(row["expected"], row["actual"])
            actual = result.status
            observed = result.equivalent
            if observed is None:
                if actual in ("inconclusive", "parse_failure", "unsupported_expression"):
                    actual = "invalid_reference" if result.side == "expected" else "review"
                if actual != "review":
                    observed = "error"
            yield row["id"], mode, row["expected_decision"], actual, result.status, observed

    reports = {}
    buckets = {True: "match", False: "different", "equivalent": "match",
               "not_equivalent": "different", "error": "error"}
    for name in ("contract", "completions", "answer-headings", "rubrics"):
        if name == "rubrics":
            path = ROOT / "examples" / "grading-rubrics.jsonl"
            content = path.read_text(encoding="utf-8").encode("utf-8")
            checks = rubric_checks(map(json.loads, content.splitlines()))
        else:
            path = ROOT / "fixtures" / f"{name}.json"
            content = path.read_text(encoding="utf-8").encode("utf-8")
            checks = fixture_checks(name, json.loads(content))
        counts = collections.Counter()
        outcomes = {key: collections.Counter() for key in ("match", "different", "ungraded")}
        differences = []
        for case, mode, label, actual, status, observed in checks:
            counts[status] += 1
            outcomes[buckets.get(label, "ungraded")][buckets.get(observed, "ungraded")] += 1
            if actual != label:
                differences.append({"case": case, "mode": mode, "label": label, "observed": actual})
        reports[name] = {"sha256": hashlib.sha256(content).hexdigest(), "checks": sum(counts.values()),
                         "statuses": counts, "expected_by_observed": outcomes, "differences": differences}
    return reports


def corpus():
    rows = []
    def row(group, a, b, truth):
        rows.append((group, "$" + a + "$", "$" + b + "$", truth))
    for i in range(1, 9):
        row("fraction", f"{i}/9", f"{2*i}/{18 if i % 2 else 19}", i % 2 == 1)
    for i in range(1, 5):
        row("polynomial", f"(x+{i})^2", f"x^2+{2*i}*x+{i*i}", True)
        row("polynomial", f"x+{i}", f"x+{i+1}", False)
    row("relation", "1<x<3", "3>x>1", True)
    row("relation", "x<2", "x<=2", False)
    row("relation", "1<x<3", "1<x<3<5", True)
    row("relation", "3=4", "1=1", False)
    row("slanted_inequality", r"x \geqslant -2", r"-2 \leq x", True)
    row("slanted_inequality", r"-1 \leqslant x<4", r"-1<x<4", False)
    row("slanted_inequality", "3/2 ⩽ x", "x ⩾ 3/2", True)
    row("slanted_inequality", "x ⩾ 3/2", "x>3/2", False)
    row("absolute_value", "|x|<1", "-1<x<1", True)
    row("absolute_value", "|2*x-1|<=3", "-1<=x<=2", True)
    row("absolute_value", "|x|<2", "-2<=x<=2", False)
    row("absolute_value", "|x|=x", "x>=0", True)
    row("absolute_value", "|x|>1", "x>1", False)
    row("absolute_value", "|x+1|=|x-1|", "x=0", True)
    rows.append(("completion", "$1/2$", "A line of working. " * 160 + r"Therefore $\boxed{\frac{1}{2}}$.", True))
    rows.append(("completion", "$1/2$", "A line of working. " * 160 + r"Therefore $\boxed{\frac{1}{3}}$.", False))
    rows.append(("malformed", "$1$", "$1+$", None))
    return rows


def stats(samples):
    values = sorted(samples)
    return {"n": len(values), "median_us": round(statistics.median(values)/1000, 3),
            "p95_us": round(nearest_rank(values, 95)/1000, 3)}


def checked_batch(fn, truth, repeats):
    """Only report timings if each returned score agrees with its fixture."""
    times = []
    for index in range(repeats + 1):
        start = now()
        scores = fn()
        elapsed = now() - start
        if scores != truth:
            raise ValueError("batch did not return the expected ordered verdicts")
        if index:
            times.append(elapsed)
    return times


def adapter(engine, cache):
    """Return prepare, verify-prepared-candidate, eligible groups."""
    groups = {"fraction", "polynomial", "relation", "slanted_inequality", "absolute_value", "completion", "malformed"}
    if engine == "verimath":
        from verimath import Verifier
        v = Verifier(cache_size=0, completion=True)
        prepare = v.prepare
        grade = lambda ref, s: ref.verify(s).equivalent
    elif engine.startswith("math-verify"):
        from math_verify import parse, verify
        prepare = lambda s: parse(s, parsing_timeout=None, raise_on_error=True)
        grade = lambda ref, s: bool(verify(ref, prepare(s), timeout_seconds=None, raise_on_error=True))
    elif engine == "mathhook":
        import mathhook
        prepare = lambda s: mathhook.parse(s[1:-1])
        grade = lambda ref, s: (ref - prepare(s)).expand().simplify().is_zero()
        groups = {"fraction", "polynomial"}
    elif engine == "sympy":
        import sympy
        # Only literal expressions from corpus() enter sympify.
        prepare = lambda s: sympy.sympify(s[1:-1].replace("^", "**"), rational=True)
        grade = lambda ref, s: sympy.expand(ref - prepare(s)) == 0
        groups = {"fraction", "polynomial"}
    elif engine == "fraction":
        from fractions import Fraction
        prepare = lambda s: Fraction(s[1:-1])
        grade = lambda ref, s: ref == prepare(s)
        groups = {"fraction"}
    if cache:
        # Only the reference lookup is cached here. Capture the original
        # candidate parser in grade before wrapping prepare.
        read_reference = functools.lru_cache(maxsize=32)(prepare)
    else:
        read_reference = prepare
    return read_reference, grade, groups


def classify(truth, fn, *args):
    start = now()
    try:
        value = fn(*args)
        label = ("ungraded" if value is None else
                 "decided_unlabelled" if truth is None else
                 "correct" if value == truth else
                 "false_positive" if value else "false_negative")
    except Exception as e:
        label = "error_" + type(e).__name__
    return now() - start, label


def peak_memory():
    import psutil
    info = psutil.Process().memory_info()
    if hasattr(info, "peak_wset"):
        return round(info.peak_wset/2**20, 2)
    import resource
    size = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return round(size/(2**20 if sys.platform == "darwin" else 1024), 2)


def prepared_comparator(engine):
    if engine == "verimath":
        return lambda a,b: a.compare(b).equivalent
    if engine.startswith("math-verify"):
        from math_verify import verify
        return lambda a,b: bool(verify(a,b,timeout_seconds=None,raise_on_error=True))
    if engine == "mathhook":
        return lambda a,b: (a-b).expand().simplify().is_zero()
    if engine == "sympy":
        from sympy import expand
        return lambda a,b: expand(a-b) == 0
    return lambda a,b: a == b


def run(engine, rounds):
    logging.disable(logging.CRITICAL)
    rows = corpus()
    if engine == "texform":
        start = now()
        import texform
        p = texform.Parser()
        cold = now() - start
        group = [s[1:-1] for g, _, s, _ in rows if g in {"fraction","polynomial"}]
        for s in group:
            p.parse(s)
        lat = [classify(None, p.parse, s)[0] for _ in range(rounds) for s in group]
        return {"parser_init_us": cold/1000, "parse_only": stats(lat), "peak_rss_mib": peak_memory()}
    start = now()
    prepare, grade, groups = adapter(engine, False)
    imported = now()
    grade(prepare(rows[0][1]), rows[0][2])
    cold_end = now()
    eligible = [r for r in rows if r[0] in groups]
    result = {"import_and_init_us": (imported-start)/1000, "first_pair_us": (cold_end-imported)/1000}
    if engine in {"verimath", "fraction"}:
        if engine == "verimath":
            from verimath import verify
            integer_equal = lambda a,b: verify(a,b).equivalent
        else:
            integer_equal = lambda a,b: int(a) == int(b)
        numbers = [(str(n), f"+{n:05}") for n in range(40,104)]
        result["integer_literal_only"] = stats([classify(True,integer_equal,a,b)[0]
            for _ in range(rounds) for a,b in numbers])
    for cached in [False, True]:
        prepare, grade, _ = adapter(engine, cached)
        def pair(a,b):
            return grade(prepare(a), b)
        for _, a, b, truth in eligible:
            classify(truth, pair, a, b)
        times = collections.defaultdict(list)
        counts = collections.defaultdict(collections.Counter)
        sweep = []
        for _ in range(rounds):
            begin = now()
            for g,a,b,truth in eligible:
                elapsed, label = classify(truth, pair, a,b)
                times[g].append(elapsed)
                counts[g][label] += 1
            sweep.append(now()-begin)
        result["ref_cache_" + ("on" if cached else "off")] = {
            "groups": {g: {**stats(values), "outcomes": counts[g]} for g,values in times.items()},
            "sweep_pairs_per_sec": round(len(eligible)*1e9/statistics.median(sweep), 1)}
    a,b = rows[0][1:3]
    prepare, grade, _ = adapter(engine, False)
    ref = prepare(a)
    pred = prepare(b)
    compare = prepared_comparator(engine)
    result["compare_prepared_only"] = stats([classify(True,compare,ref,pred)[0] for _ in range(64)])
    both = functools.lru_cache(maxsize=64)(prepare)
    def both_cached(a,b):
        return compare(both(a),both(b))
    common = [r for r in eligible if r[0] in {"fraction","polynomial"}]
    for _,a1,b1,truth in common:
        classify(truth,both_cached,a1,b1)
    samples = [classify(truth,both_cached,a1,b1) for _ in range(rounds) for _,a1,b1,truth in common]
    result["both_operands_cached"] = {**stats([s for s,_ in samples]),
        "outcomes": collections.Counter(label for _,label in samples)}
    # A new numerator and denominator every call. No priming of fixture inputs.
    fresh = [classify(True, lambda a,b: grade(prepare(a),b), f"${i}/197$", f"${2*i}/394$")
             for i in range(100,132)]
    result["distinct_fractions"] = {**stats([s for s,_ in fresh]),
        "outcomes": collections.Counter(label for _,label in fresh)}
    result["warm_prepare"] = stats([classify(None,prepare,a)[0] for _ in range(32)])
    result["warm_candidate_with_prepared_ref"] = stats([classify(None,grade,ref,b)[0] for _ in range(32)])
    tracemalloc.start()
    for _,a,b,truth in eligible:
        classify(truth, pair, a, b)
    result["python_traced_peak_bytes_one_sweep"] = tracemalloc.get_traced_memory()[1]
    tracemalloc.stop()
    if engine == "verimath":
        from verimath import Verifier
        result["batch"] = {}
        pairs = [(a,b) for g,a,b,_ in eligible if g in {"fraction","polynomial"}]*64
        for workers in [1,2,4,8]:
            v = Verifier(workers=workers)
            truth = [t for g,_,_,t in eligible if g in {"fraction","polynomial"}]*64
            times = checked_batch(lambda: [r.equivalent for r in v.verify_batch(pairs)], truth, 15)
            result["batch"][workers] = {**stats(times), "pairs": len(pairs),
                "pairs_per_sec": round(1e9*len(pairs)/statistics.median(times), 1)}
        v = Verifier(workers=4)
        def native_batch():
            return [r.equivalent for r in v.verify_batch(pairs[:128])]
        times = checked_batch(native_batch, truth[:128], 15)
        result["native_common_batch"] = {**stats(times), "pairs":128,
            "pairs_per_sec": round(128e9/statistics.median(times),1)}
        result["tiny_work_budget"] = Verifier(work=8).verify("1", "1+1+1+1").status
        result["zero_deadline"] = Verifier(timeout_ms=0).verify("1","1").status
    # Identical ordered batch for every scalar-capable engine. Include Python
    # dispatch, both parsers, result materialization and the reference cache.
    if {"fraction","polynomial"} <= groups:
        prepare, grade, _ = adapter(engine, True)
        pairs = [(a,b) for g,a,b,_ in eligible if g in {"fraction","polynomial"}]*8
        def batch():
            return [grade(prepare(a), b) for a,b in pairs]
        truth = [t for g,_,_,t in eligible if g in {"fraction","polynomial"}]*8
        times = checked_batch(batch, truth, 9)
        result["serial_common_batch"] = {**stats(times), "pairs":len(pairs),
            "pairs_per_sec": round(1e9*len(pairs)/statistics.median(times), 1)}
    result["peak_rss_mib"] = peak_memory()
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--worker")
    parser.add_argument("--engine", action="append", choices=ENGINES,
                        help="run one engine (repeatable). The default runs all six")
    parser.add_argument("--check-contract", action="store_true",
                        help="check the installed VeriMath package against the checkout's labelled fixtures; exit 1 on disagreement")
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--math-verify-src", action="append", type=Path, default=[])
    parser.add_argument("--wheel", type=Path, help="check the installed native module against this VeriMath wheel")
    parser.add_argument("--output", type=Path, help="report path (default: a new .tools/benchmarks run)")
    opts = parser.parse_args()
    if opts.rounds < 1:
        parser.error("--rounds must be positive")
    if opts.worker:
        data = run(opts.worker, opts.rounds)
        if opts.worker.startswith("math-verify@"):
            checkout = Path(os.environ["PYTHONPATH"]).resolve()
            assert Path(sys.modules["math_verify"].__file__).resolve().is_relative_to(checkout)
        print(json.dumps(data))
        return
    if opts.output is None:
        opts.output = new_run("compare") / "report.json"
        print(f"Report: {opts.output}", flush=True)
    selected = dict.fromkeys(opts.engine or ENGINES)
    if opts.check_contract and "verimath" not in selected:
        parser.error("--check-contract requires the verimath engine")
    cases = [(name, None) for name in selected]
    for path in opts.math_verify_src:
        rev = subprocess.check_output(["git","-C",str(path),"rev-parse","HEAD"],text=True).strip()
        cases.append(("math-verify@" + rev, str((path/"src").resolve())))
    result = {"platform": platform.platform(), "cpu": platform.processor(), "logical_cpus": os.cpu_count(),
              "python": sys.version,
              "host_rustc": subprocess.check_output(["rustc","-Vv"], text=True).strip() if shutil.which("rustc") else None,
              "packages": {},
              "rounds": opts.rounds,
              "corpus_sha256": hashlib.sha256(json.dumps(corpus()).encode()).hexdigest(), "runs": {}}
    for package in ("verimath", "math-verify", "latex2sympy2-extended", "antlr4-python3-runtime",
                    "sympy", "mathhook", "texform", "maturin", "psutil"):
        try:
            result["packages"][package] = version(package)
        except PackageNotFoundError:
            pass  # An unselected engine need not be installed.
    if opts.wheel:
        from verimath import _native
        module = Path(_native.__file__)
        with ZipFile(opts.wheel) as archive:
            if archive.read("verimath/" + module.name) != module.read_bytes():
                raise ValueError("installed native module differs from the supplied wheel")
        result["wheel"] = {"name": opts.wheel.name, "sha256": hashlib.sha256(opts.wheel.read_bytes()).hexdigest()}
    for name, src in cases:
        env = os.environ.copy()
        if src:
            env["PYTHONPATH"] = src
        data = subprocess.check_output([sys.executable,__file__,"--worker",name,"--rounds",str(opts.rounds)],
                                      env=env, text=True, timeout=360)
        run_data = json.loads(data)
        result["runs"][name] = run_data
        batch = run_data.get("serial_common_batch")
        print(f"{name}: {batch['median_us']/1000:.3f} ms for {batch['pairs']} ordered pairs"
              if batch else f"{name}: finished", flush=True)
        opts.output.write_text(json.dumps(result,indent=2)+"\n", encoding="utf-8")
    if opts.check_contract:
        result["contract"] = reports = contract_report()
        opts.output.write_text(json.dumps(result, indent=2)+"\n", encoding="utf-8")
        checks = sum(r["checks"] for r in reports.values())
        differences = sum(len(r["differences"]) for r in reports.values())
        print(f"Contract: {checks} checks, {differences} differences")
        return int(differences != 0)


if __name__ == "__main__":
    raise SystemExit(main())
