"""Replay pinned OpenR1 files and time a TeXForm frontend on the newly decided pairs."""
import argparse
from collections import Counter
from importlib.metadata import version
import json
import math
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns


def final_box(text):
    """Read the terminal boxed expression independently on the nine reviewed replies."""
    _, marker, tail = text.rpartition(r"\boxed{")
    assert marker
    depth = 1
    for index, char in enumerate(tail):
        depth += (char == "{") - (char == "}")
        if depth == 0:
            assert tail[index + 1:].strip() in (r"\]", r"\).")
            return tail[:index]
    raise ValueError("Unclosed box")


def exact_formula(formula):
    from sympy import Float, Rational
    from sympy.parsing.latex import parse_latex

    if re.fullmatch(r"\d+\.\d+", formula.strip()):
        return Rational(formula.strip())
    # These reviewed operands use matched parentheses. SymPy's strict ANTLR
    # parser accepts their ordinary spelling, including the implicit products.
    plain = formula.replace(r"\left(", "(").replace(r"\right)", ")")
    expr = parse_latex(plain.strip(), strict=True)
    assert not expr.has(Float) and all(str(s) == "x" for s in expr.free_symbols)
    return expr


def replay(source, pin, interpreters, directory):
    from openr1_import import digest, grade
    from sympy import simplify
    from verimath import Verifier

    assert digest(source) == pin["input_sha256"]
    outputs = [directory / f"{i}.jsonl" for i in range(2)]
    for exe, out in zip(interpreters, outputs, strict=True):
        summary = grade([exe, "-Im", "verimath", "batch", "--workers", "4"], source, out)
        assert summary["rows"] == pin["rows"]
    changes = Counter()
    reviewed = []
    verifier = Verifier(completion=True)
    with source.open("rb") as rows, outputs[0].open("rb") as old, outputs[1].open("rb") as new:
        for line, (raw, a, b) in enumerate(zip(rows, old, new, strict=True), 1):
            if a == b:
                continue
            row, before, after = map(json.loads, (raw, a, b))
            assert row["id"] == before["id"] == after["id"] and before["line"] == after["line"] == line
            previous, current = before["result"]["status"], after["result"]["status"]
            assert previous not in ("equivalent", "not_equivalent")
            changes[f"{previous} -> {current}"] += 1
            if current not in ("equivalent", "not_equivalent"):
                continue
            key, submitted = row["expected"], final_box(row["actual"])
            equal = simplify(exact_formula(key) - exact_formula(submitted)) == 0
            assert equal == (current == "equivalent")
            assert verifier.verify(submitted, row["actual"]).equivalent is True
            assert verifier.verify(f"({submitted})+1", row["actual"]).equivalent is False
            reviewed.append(dict(line=line, id=row["id"], expected=key, submitted=submitted, status=current))
    return dict(shard=pin["shard"], rows=pin["rows"], input_sha256=pin["input_sha256"],
                identical=pin["rows"] - sum(changes.values()), transitions=changes, reviewed=reviewed)


def measure(pairs):
    from texform import TransformEngine
    from verimath import Verifier

    verifier = Verifier(cache_size=0)
    engine = TransformEngine(profile="equiv")

    def grade(a, b):
        return verifier.verify(a, b).status

    def normalize_and_grade(a, b):
        return grade(engine.normalize(a), engine.normalize(b))

    def compact(text):
        parsed = engine.parse(text)
        assert not parsed["diagnostics"]
        document = parsed["document"]
        engine.transform(document)
        return document.to_latex(style="compact")

    def compact_and_grade(a, b):
        return grade(compact(a), compact(b))

    methods = {"native": grade, "equiv_then_native": normalize_and_grade,
               "compact_equiv_then_native": compact_and_grade}
    outcomes = {name: [method(a, b) for a, b in pairs] for name, method in methods.items()}
    samples = {name: [] for name in methods}
    for trial in range(12):
        order = list(methods)
        shift = trial % len(order)
        for name in order[shift:] + order[:shift]:
            method = methods[name]
            start = perf_counter_ns()
            for _ in range(100):
                for a, b in pairs:
                    method(a, b)
            if trial:
                samples[name].append((perf_counter_ns() - start) / (100 * len(pairs) * 1000))
    return {"verimath": version("verimath"), "texform": version("texform"), "pairs": len(pairs),
            "methods": {name: dict(statuses=Counter(outcomes[name]), us_per_pair=values,
                                   median_us=median(values), p95_us=sorted(values)[math.ceil(.95*len(values))-1])
                        for name, values in samples.items()}}


def main():
    if sys.argv[1:] == ["--time-pairs"]:
        print(json.dumps(measure(json.load(sys.stdin))))
        return
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("inputs", type=Path, nargs=3)
    args.add_argument("--baseline-python", type=Path, required=True)
    args.add_argument("--output", type=Path, required=True)
    options = args.parse_args()
    pins = json.loads(Path(__file__).with_name("parallel-jsonl-results.json").read_bytes())
    interpreters = [str(options.baseline_python.resolve()), sys.executable]
    with TemporaryDirectory() as tmp:
        field = [replay(src, pin, interpreters, Path(tmp))
                 for src, pin in zip(options.inputs, pins["field"], strict=True)]
    pairs = [(r["expected"], r["submitted"]) for shard in field for r in shard["reviewed"]]
    timings = [json.loads(subprocess.check_output([exe, __file__, "--time-pairs"],
                                                   input=json.dumps(pairs), text=True)) for exe in interpreters]
    report = dict(dataset=pins["dataset"], revision=pins["revision"], platform=platform.platform(),
                  python=platform.python_version(), sympy=version("sympy"), antlr=version("antlr4-python3-runtime"),
                  field=field, timings=timings)
    options.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for part in field:
        print(f"Shard {part['shard']}: {len(part['reviewed'])} new grades, {part['identical']} unchanged")
    for run in timings:
        for name, result in run["methods"].items():
            print(f"{run['verimath']} {name}: {result['median_us']:.2f} us/pair, {result['statuses']}")


if __name__ == "__main__":
    main()
