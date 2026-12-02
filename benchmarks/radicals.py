"""Replay two complete field samples and measure scalar decisions on labelled controls."""
import argparse
from collections import Counter
from functools import lru_cache
import hashlib
from importlib.metadata import version
import json
import logging
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
import tempfile
from time import perf_counter_ns

import sympy as sp
from lark.exceptions import LarkError
from sympy.parsing.latex import parse_latex
from verimath import Verifier

from jsonl import make_workload
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS

DECISIONS = {"equivalent", "not_equivalent"}


def final_box(text):
    text = text.strip()
    if text.startswith("<think>"):
        _, close, text = text.partition("</think>")
        if not close:
            return None
    match = re.search(r"\\boxed\{(.+)\}\s*(\\\]|\\\)|\$\$|\$)?\s*\.?\s*$", text, re.S)
    if not match or text.count(r"\boxed{") != 1:
        return None
    close = match.group(2)
    prefix = text[:match.start()].rstrip()
    if close and not prefix.endswith({r"\]": r"\[", r"\)": r"\(", "$": "$", "$$": "$$"}[close]):
        return None
    if not close and prefix.endswith(("+", "-", "*", "/", "=", "^", "{", "(", "\\cdot", "\\times", "\\sqrt")):
        return None
    return match.group(1)


@lru_cache(maxsize=512)
def exact_latex(text, *, allow_pi=False):
    if text is None or len(text) > 240:
        return None
    text = text.strip().replace(r"\dfrac", r"\frac").replace(r"\tfrac", r"\frac")
    # The Lark grammar accepts a free letter here. Reserve it for the
    # complete TeX control word and bind it to SymPy's exact constant below.
    if "z" in text:
        return None
    if allow_pi:
        if re.fullmatch(r"[+-]?(?:[0-9]{1,32})?\.[0-9]{1,32}", text):
            return sp.Rational(text)
        text = re.sub(r"\\pi(?![a-zA-Z])", " z ", text).replace("π", " z ")
    if (not re.fullmatch(r"(?:[z0-9\s+*/.^(){}-]|\\(?:sqrt|frac|cdot|times|left|right))+", text)
            or re.search(r"\d{7}", text) or text.count("^") > 1
            or ("^" in text and not re.search(r"\^(?:[0-8](?!\d)|\{[0-8]\})", text))):
        return None
    try:
        expr = parse_latex(text, backend="lark")
    except (LarkError, ValueError, TypeError, SyntaxError):
        return None
    if allow_pi and isinstance(expr, sp.Expr):
        expr = expr.xreplace({sp.Symbol("z"): sp.pi})
    if not isinstance(expr, sp.Expr) or expr.free_symbols or expr.has(sp.Float) or expr.is_real is not True:
        return None
    return expr


def algebraically_equal(first, second):
    z = sp.Dummy()
    # An algebraic number is zero iff its minimal polynomial vanishes at zero.
    return bool(sp.minimal_polynomial(first - second, z).subs(z, 0) == 0)


def field(shard, index, baseline):
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory, "answers.jsonl")
        make_workload(shard, path, 1024, index)
        rows = [json.loads(s) for s in path.read_bytes().splitlines()]
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        def run(python):
            p = subprocess.run([python, "-I", "-m", "verimath", "batch", "--completion", str(path)],
                               capture_output=True, timeout=90)
            summary = json.loads(p.stderr)
            verdicts = [json.loads(s) for s in p.stdout.splitlines()]
            if (p.returncode not in (0, 2) or summary["invalid_records"] or
                    [r["id"] for r in verdicts] != [r["id"] for r in rows]):
                raise RuntimeError("incomplete field grading")
            return [r["result"]["status"] for r in verdicts]
        old, new = run(str(baseline)), run(sys.executable)
    new_rows, oracle, controls = [], Counter(), Counter()
    eligible, labelled, readable = 0, Counter(), []
    v = Verifier()
    for row, before, after in zip(rows, old, new):
        if before in DECISIONS and before != after:
            raise AssertionError(("previously decided row changed", row["id"], before, after))
        gained = before not in DECISIONS and after in DECISIONS
        includes_root = r"\sqrt" in row["expected"]
        if not gained and not includes_root:
            continue
        body = final_box(row["actual"])
        key, candidate = exact_latex(row["expected"]), exact_latex(body)
        label = None
        if key is not None and candidate is not None:
            label = algebraically_equal(key, candidate)
            if after in DECISIONS and label != (after == "equivalent"):
                raise AssertionError(("oracle disagreement", row["id"], key, candidate, after))
        if includes_root and key is not None:
            eligible += 1
            if label is not None:
                labelled[f"{label}/{after}"] += 1
                readable.append((row, key, candidate))
        if not gained:
            continue
        oracle[str(label)] += 1
        shift = v.verify(row["expected"], f"({row['expected']})+1/101").status
        controls[shift] += 1
        if shift != "not_equivalent":
            raise AssertionError(("shifted key", row["id"], shift))
        new_rows.append(dict(id=row["id"], status=after, sympy_equivalent=label))
    # Pair each key with the next distinct, independently readable submitted
    # answer. Preserve the whole original model completion for extraction.
    reassigned = Counter()
    completion = Verifier(completion=True)
    for i, (row, key, _) in enumerate(readable):
        for j in range(1, len(readable)):
            other, _, candidate = readable[(i + j) % len(readable)]
            if not algebraically_equal(key, candidate):
                status = completion.verify(row["expected"], other["actual"]).status
                reassigned[status] += 1
                if status == "equivalent":
                    raise AssertionError(("credited wrong reassigned completion", row["id"], other["id"]))
                break
    return dict(shard=index, shard_sha256=SHARDS[index], input_sha256=digest, rows=len(rows),
                baseline=Counter(old), candidate=Counter(new), oracle=oracle, shifted_keys=controls,
                independently_parsed_radical_keys=eligible, independently_labelled_pairs=labelled,
                reassigned_model_completions=reassigned,
                new_decisions=new_rows)


def timed(run, expected, repeats=21):
    if run() != expected:
        raise AssertionError("incorrect result on labelled workload")
    times = []
    for _ in range(repeats):
        start = perf_counter_ns()
        results = run()
        times.append(perf_counter_ns() - start)
        if results != expected:
            raise AssertionError("verdicts changed")
    return dict(median_ms=statistics.median(times)/1e6, p95_ms=sorted(times)[-2]/1e6, samples_ns=times)


def timings():
    from math_verify import LatexExtractionConfig, parse, verify
    cases = []
    for d in (2, 3, 5, 6, 7, 10, 11, 13):
        for n in (1, 3):
            key = rf"\frac{{{n}\sqrt{{{d}}}}}{{2}}"
            equal = rf"\frac{{\sqrt{{{4*n*n*d}}}}}{{4}}"
            cases.extend([(key, equal, True), (key, equal + r"+\frac{1}{101}", False)])
    expected = [truth for _, _, truth in cases]
    v = Verifier()
    ready = {key: v.prepare(key) for key, _, _ in cases}
    ours = timed(lambda: [ready[k].verify(a).equivalent for k, a, _ in cases], expected)
    config = [LatexExtractionConfig()]
    def parsed(s):
        return parse("$"+s+"$", extraction_config=config, parsing_timeout=None,
                     fallback_mode="no_fallback", raise_on_error=True)
    upstream = {key: parsed(key) for key, _, _ in cases}
    other = timed(lambda: [verify(upstream[k], parsed(a), timeout_seconds=None, raise_on_error=True)
                           for k, a, _ in cases], expected)
    return dict(pairs=len(cases), equivalent=sum(expected), verimath=ours, math_verify=other)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=2, type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    baseline = args.baseline_python.absolute()
    baseline_version = subprocess.check_output([str(baseline), "-I", "-c",
        "from importlib.metadata import version;print(version('verimath'))"], text=True).strip()
    if baseline_version != "0.1.0rc10":
        raise ValueError("expected a released RC10 baseline")
    reports = [field(shard, i, baseline) for i, shard in enumerate(args.shards)]
    logging.getLogger("math_verify").setLevel(logging.ERROR)
    measurements = timings()
    report = dict(dataset=DATASET, revision=REVISION, baseline_version=baseline_version,
                  versions={p: version(p) for p in ("verimath","sympy","lark","math-verify","pyarrow")},
                  python=platform.python_version(), platform=platform.platform(), field=reports, timing=measurements)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    for r in reports:
        print(f"Shard {r['shard']}: {len(r['new_decisions'])} additional decisions; SymPy labels {dict(r['oracle'])}")
    for engine in ("verimath", "math_verify"):
        print(f"{engine}: {measurements[engine]['median_ms']:.3f} ms median per 32 labelled pairs")


if __name__ == "__main__":
    main()
