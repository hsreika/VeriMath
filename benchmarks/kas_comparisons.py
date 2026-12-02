"""Replay Khan Academy's pinned, form-insensitive algebra comparisons."""

import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
from time import perf_counter_ns

from verimath import Verifier


REVISION = "8dab55af07eb90ef1a0696b5dd54efafbd17dc7a"
SHA256 = "f4ff13fa81e88278718f74b56a4bf07306372579cbaa847b60f80258043cd556"
STRING = r'"(?:[^"\\]|\\.)*"'
LITERAL = re.compile(
    rf'expect\(({STRING})\)\.(not\.)?toEqualExpr\(\s*({STRING}),?\s*\);'
)


def cases(path):
    source = path.read_bytes()
    if hashlib.sha256(source).hexdigest() != SHA256:
        raise ValueError("Expected the pinned KAS comparison suite")
    text = source.decode().split('    test("evaluating and comparing form"')[0]
    text = re.sub(r"(?m)^\s*//[^\n]*", lambda m: "\n" * m[0].count("\n"), text)
    rows = []
    literals = list(LITERAL.finditer(text))
    assert len(literals) + 3 == text.count(".toEqualExpr(")
    for match in literals:
        line = 1 + text.count("\n", 0, match.start())
        actual, negated, expected = match.groups()
        rows.append((line, 0, json.loads(expected), json.loads(actual), not negated))
    # Three upstream loops compare the first form in an array with every member.
    for match in re.finditer(r"const (forms\d*) = \[([^\]]+)\];", text):
        name, contents = match.groups()
        assert f"expect({name}[0]).toEqualExpr(form);" in text
        forms = [json.loads(token) for token in re.findall(STRING, contents)]
        line = 1 + text.count("\n", 0, match.start())
        rows.extend((line, i, form, forms[0], True) for i, form in enumerate(forms, 1))
    # Count each oriented pair once, including one occurrence of a 50-repeat case.
    seen = {}
    for line, item, key, actual, label in sorted(rows):
        pair = (key, actual)
        if pair in seen:
            assert seen[pair] == label
            continue
        seen[pair] = label
        words = set(re.findall(r"[A-Za-z]+", key + " " + actual))
        variables = {w for w in words if len(w) == 1 and w not in {"e", "f", "g", "h"}}
        variable = next(iter(variables)) if len(variables) == 1 else "x"
        yield line, item, key, actual, label, variable


def measure(rows, verifiers):
    def sweep():
        return [verifiers[var].verify(key, actual).status for _, _, key, actual, _, var in rows]

    statuses = sweep()
    elapsed = []
    for _ in range(51):
        start = perf_counter_ns()
        observed = sweep()
        elapsed.append(perf_counter_ns() - start)
        assert observed == statuses
    return statuses, elapsed


def measure_kas(rows, package_dir):
    runner = Path(__file__).with_name("kas_baseline.mjs")
    upstream = json.loads(subprocess.check_output(
        ["node", str(runner), str(package_dir.resolve())],
        input=json.dumps([(r[2], r[3]) for r in rows]).encode(),
    ))
    assert len(upstream["outcomes"]) == len(rows)
    upstream["disagreements"] = [
        [line, item] for (line, item, _, _, label, _), grade in zip(rows, upstream["outcomes"], strict=True)
        if grade != label
    ]
    upstream["ungraded"] = upstream["outcomes"].count(None)
    upstream["median_ms"] = median(upstream["samples_ns"])/1e6
    upstream["p95_ms"] = sorted(upstream["samples_ns"])[48]/1e6
    return upstream


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--upstream", type=Path, help="directory containing the pinned npm installation")
    args = parser.parse_args()
    rows = list(cases(args.source))
    verifiers = {v: Verifier(variable=v, cache_size=0) for v in {r[-1] for r in rows}}

    statuses, elapsed = measure(rows, verifiers)
    totals = Counter()
    groups = {}
    for (line, item, _, _, label, _), status in zip(rows, statuses, strict=True):
        decision = {"equivalent": True, "not_equivalent": False}.get(status)
        outcome = "ungraded" if decision is None else ("accept" if decision else "reject")
        category = ("label_true" if label else "label_false") + "/" + outcome
        totals[category] += 1
        groups.setdefault(status, []).append(f"{line}.{item}" if item else str(line))
    report = dict(source_revision=REVISION, source_sha256=SHA256, verimath=version("verimath"),
                  python=platform.python_version(), platform=platform.platform(), pairs=len(rows),
                  counts=dict(totals), by_source_line=groups, samples_ns=elapsed,
                  median_ms=median(elapsed)/1e6, p95_ms=sorted(elapsed)[48]/1e6)
    if args.upstream:
        upstream = measure_kas(rows, args.upstream)
        shared = [
            row for row, status, grade in zip(rows, statuses, upstream["outcomes"], strict=True)
            if grade == row[4] and status == ("equivalent" if row[4] else "not_equivalent")
        ]
        _, shared_times = measure(shared, verifiers)
        native = measure_kas(shared, args.upstream)
        report["shared"] = dict(pairs=len(shared), verimath_samples_ns=shared_times,
                                verimath_median_ms=median(shared_times)/1e6,
                                verimath_p95_ms=sorted(shared_times)[48]/1e6, upstream=native)
        report["upstream"] = upstream
        print(f"KAS graded {len(rows) - upstream['ungraded']}/{len(rows)}, median {upstream['median_ms']:.3f} ms")
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    graded = sum(s in {"equivalent", "not_equivalent"} for s in statuses)
    print(f"{report['verimath']} graded {graded}/{len(rows)} pairs")
    print(dict(sorted(totals.items())))
    print(f"Median {report['median_ms']:.3f} ms, p95 {report['p95_ms']:.3f} ms")


if __name__ == "__main__":
    main()
