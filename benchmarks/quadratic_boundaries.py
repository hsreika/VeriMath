"""Check quadratic boundaries on labelled predicates and a fixed OpenR1 development sample."""

import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
import random
import re
import subprocess
import sys

import sympy as sp
from sympy.parsing.latex import parse_latex
from verimath import _native
from verimath.openr1 import _choices

from fourth_roots import invoke
from openr1_compare import HERE, digest
from openr1_full import source
from quadratic_relations import corpus as rational_corpus
from radicals import final_box


def corpus():
    x = sp.Symbol("x")
    cases = []
    for center, d, slope in [(0, 2, 2), (1, 3, -2), (-2, 5, 3), (sp.Rational(1, 2), 6, -3)]:
        shifted = sp.latex(x - center)
        root = sp.sqrt(d)
        quadratic = sp.latex(sp.expand((x - center) ** 2 - d))
        low, high = sp.latex(center - root), sp.latex(center + root)
        for op, changed in [("<", r"\le"), (r"\le", "<")]:
            for equivalent in (True, False):
                right = op if equivalent else changed
                cases.append((quadratic + op + "0", f"{low} {op} x {right} {high}", equivalent))
                cases.append(
                    (rf"\left|{shifted}\right|{op}{sp.latex(root)}", quadratic + right + "0", equivalent)
                )
                reversed_op = {r"\le": r"\ge", "<": ">"}[right] if slope < 0 else right
                cases.append(
                    (
                        sp.latex(slope * (x - center)) + op + sp.latex(root),
                        "x" + reversed_op + sp.latex(center + root / slope),
                        equivalent,
                    )
                )
    random.Random(1729).shuffle(cases)
    assert len(set((a, b) for a, b, _ in cases)) == len(cases)
    return cases


def parse_intervals(text):
    """Independent reader restricted to terminal unions of numerical intervals."""

    def endpoint(value):
        value = value.strip().replace(r"\dfrac", r"\frac")
        if value in (r"+\infty", r"\infty", r"-\infty"):
            return -sp.oo if value.startswith("-") else sp.oo
        if len(value) > 160 or not re.fullmatch(r"(?:[0-9{}()+*/\s-]|\\(?:frac|sqrt))+", value):
            raise ValueError("unrecognised endpoint")
        result = parse_latex(value, backend="lark")
        if not isinstance(result, sp.Expr) or result.is_real is not True or result.free_symbols:
            raise ValueError("uncertified endpoint")
        return result

    parts = []
    for part in text.replace(r"\left", "").replace(r"\right", "").split(r"\cup"):
        match = re.fullmatch(r"\s*([\[(])([^,]+),([^,]+)([\])])\s*", part)
        if not match:
            raise ValueError("unrecognised interval")
        start, lo, hi, end = match.groups()
        a, b = endpoint(lo), endpoint(hi)
        if a > b or (a == -sp.oo and start == "[") or (b == sp.oo and end == "]"):
            raise ValueError("invalid interval")
        parts.append(sp.Interval(a, b, left_open=start == "(", right_open=end == ")"))
    return sp.Union(*parts)


def field(shard, previous):
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    assert digest(shard) == manifest["shards"][0]["sha256"]
    rows = []
    markers = ("<", ">", "≤", "≥", r"\le", r"\ge", r"\in", "[", "]")
    for index, row in enumerate(
        islice(source(shard, ["answer", "question_type", "problem", "generations"]), 4096)
    ):
        key = row["answer"]
        if r"\sqrt" in key and any(marker in key for marker in markers):
            assert row["question_type"] != "MCQ" or _choices(row["problem"], key) is None
            rows.extend((index, j, key, g) for j, g in enumerate(row["generations"]))
    before = invoke(previous, "replay", rows)
    after = invoke(sys.executable, "replay", rows)
    reviewed = Counter()
    new_decisions = []
    root2, root5 = sp.sqrt(2), sp.sqrt(5)
    # Derivations from the development questions are in quadratic-boundaries.md.
    answers = {
        1011: sp.Union(
            sp.Interval.open((-1 - root2) / 5, -sp.Rational(2, 5)), sp.Interval.open((root2 - 1) / 5, sp.oo)
        ),
        1137: sp.Interval.Ropen(root2 / 2, 1),
        2275: sp.Union(sp.Interval.open(-sp.oo, -2), sp.Interval.open(2 + root2, sp.oo)),
        2786: sp.Union(sp.Interval((3 - root5) / 2, 1), sp.Interval(2, (3 + root5) / 2)),
    }
    decisions = {"equivalent", "not_equivalent"}
    for (i, j, key, text), old, new in zip(rows, before, after, strict=True):
        if old[0] in decisions:
            assert old == new
        if old[0] == new[0] or new[0] not in decisions:
            continue
        box = final_box(text)
        reference = answers[i]
        assert box and parse_intervals(key) == reference
        assert (parse_intervals(box) == reference) == (new[0] == "equivalent")
        reviewed[new[0]] += 1
        new_decisions.append(
            dict(row=i, generation=j, status=new[0], response_sha256=sha256(text.encode()).hexdigest())
        )
    fingerprint = sha256()
    for row in rows:
        fingerprint.update(json.dumps(row, separators=(",", ":")).encode() + b"\n")
    return dict(
        revision=manifest["revision"],
        shard_sha256=manifest["shards"][0]["sha256"],
        input_sha256=fingerprint.hexdigest(),
        first_questions=4096,
        selected_keys=len({r[0] for r in rows}),
        generations=len(rows),
        previous=Counter(r[0] for r in before),
        development=Counter(r[0] for r in after),
        independently_reviewed=reviewed,
        new_decisions=new_decisions,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--previous-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = corpus()
    runs = {
        name: invoke(python, engine, rows)
        for name, python, engine in [
            ("previous", args.previous_python, "verimath"),
            ("development", sys.executable, "verimath"),
            ("math-verify", sys.executable, "math-verify"),
        ]
    }
    assert runs["development"]["outcomes"] == {"correct": len(rows)}
    rational_rows = rational_corpus()
    rational_runs = {
        name: invoke(python, "verimath", rational_rows)
        for name, python in [("previous", args.previous_python), ("development", sys.executable)]
    }
    assert all(r["outcomes"] == {"correct": len(rational_rows)} for r in rational_runs.values())
    previous_sha = subprocess.check_output(
        [
            args.previous_python,
            "-c",
            "import hashlib,pathlib,verimath._native as n;"
            "print(hashlib.sha256(pathlib.Path(n.__file__).read_bytes()).hexdigest())",
        ],
        text=True,
    ).strip()
    data = dict(
        controls=runs,
        rational_controls=rational_runs,
        pairs=len(rows),
        equal=sum(t for _, _, t in rows),
        timed_sweeps=3,
        corpus_sha256=sha256(json.dumps(rows).encode()).hexdigest(),
        development_native_sha256=digest(_native.__file__),
        previous_native_sha256=previous_sha,
        development_sample=field(args.shard, args.previous_python),
        python=platform.python_version(),
        platform=platform.platform(),
        cpu=platform.processor(),
        dependencies={p: version(p) for p in ("sympy", "pyarrow", "lark", "psutil", "latex2sympy2-extended")},
    )
    args.output.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(
        {name: r["outcomes"] for name, r in runs.items()},
        data["development_sample"]["independently_reviewed"],
    )


if __name__ == "__main__":
    main()
