"""Benchmark equality of rational expressions as partial functions on the real line."""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
import random
import subprocess
import sys

from trig import worker


def corpus():
    def frac(a, b):
        return rf"\frac{{{a}}}{{{b}}}"

    rows = []
    for n in (1, 2, 3, 4):
        u = f"(x-{n})"
        p = u + "^2-2"
        q = u + "^4-4"
        positive = u + "^4+" + u + "^2+1"
        another = u + "^2-3"
        nested = frac("1", frac("1", u))
        rows.extend([
            (frac(p, p), frac(q, q), True),  # q = p*(u^2+2)
            (frac(positive, positive), "1", True),
            (frac("x", u), frac("2x", rf"2\cdot{u}"), True),
            (nested, frac(u+"^2", u), True),
            (frac(p, p), "1", False),
            (nested, u, False),
            (frac("x", u), frac("x+1", u), False),
            (frac(another, another), frac(p, p), False),
        ])
    random.Random(1729).shuffle(rows)
    assert len(set(rows)) == 32
    return rows


def restriction_corpus():
    rows = []
    for n in range(1, 5):
        u = f"(x-{n})"
        at_n = rf"\frac{{{u}}}{{{u}}}"
        cancelled = rf"\frac{{{u}^2-1}}{{{u}-1}}"
        two_roots = rf"\frac{{{u}^2-2}}{{{u}^2-2}}"
        rows.extend([
            (cancelled, rf"{u}+1,\quad x\ne {n+1}", True),
            (cancelled, rf"{u}+1,\quad x\ne {n-1}", False),
            (at_n, rf"1,\frac{{1}}{{{u}}}\ne 0", True),
            ("1", rf"1,\frac{{1}}{{{u}}}\ne 0", False),
            (two_roots, rf"1,{u}^4\ne 4", True),
            (two_roots, rf"1,{u}^2\ne 3", False),
            (f"x^2-{n}x", f"x{u}", True),
            (f"x^2-{n}x+1", f"x{u}", False),
        ])
    random.Random(1729).shuffle(rows)
    assert len(set(rows)) == 32
    return rows


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


# Independently derived from the original prompts. See the domain review in
# rational-functions.md. Row 945's fractional powers introduce extra holes.
REVIEWED_DOMAINS = {
    (0, 2806): "(x^2-4*x)/(x^2-8*x+16)",
    (1, 945): "(x-2)*(x-1)/(2*x-1), x!=0, x!=1, x!=2",
    (1, 1309): "(1-2/(x-1))*((x^2-x)/(x^2-6*x+9))",
    (1, 2391): "x*(x^4-8*x^2+32)/(x^2-4)^2",
}


def sample(directory, review_domains=False):
    from openr1_full import source
    from verimath import Verifier

    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    default = Verifier()
    graders = {name: Verifier(completion=True, answer_type=name) for name in ("auto", "rational_function")}
    records = []
    audited = []
    for shard, entry in enumerate(manifest["shards"][:2]):
        path = directory / Path(entry["path"]).name
        assert digest(path) == entry["sha256"]
        for row, item in enumerate(islice(source(path, ["answer", "generations"]), 4096)):
            key = item["answer"]
            if default.verify(key, key).message != "division by a nonconstant would require a domain analysis":
                continue
            for j, response in enumerate(item["generations"]):
                outcomes = {}
                for mode, grader in graders.items():
                    r = grader.verify(key, response)
                    outcomes[mode] = [r.status, r.side]
                if review_domains and (shard, row) in REVIEWED_DOMAINS:
                    reference = REVIEWED_DOMAINS[shard, row]
                    r = graders["rational_function"].verify(reference, response)
                    audited.append(dict(shard=shard, row=row, generation=j, reference=reference, status=r.status))
                records.append(dict(shard=shard, row=row, generation=j, outcomes=outcomes,
                                    key_sha256=sha256(key.encode()).hexdigest(),
                                    response_sha256=sha256(response.encode()).hexdigest()))
    report = dict(revision=manifest["revision"], first_questions_per_shard=4096,
                shard_sha256=[s["sha256"] for s in manifest["shards"][:2]], generations=records,
                counts={mode: Counter(r["outcomes"][mode][0] for r in records) for mode in graders})

    if review_domains:
        assert Counter(r["status"] for r in audited) == {"equivalent": 4, "not_equivalent": 4}
        assert all((r["status"] == "equivalent") == (r["row"] in (2806, 2391)) for r in audited)
        report["reviewed_domains"] = audited
    return report


def changed_generations(previous, current):
    """Compare the pinned original replay with the same complete submissions."""
    fields = ("revision", "first_questions_per_shard", "shard_sha256")
    assert all(previous[k] == current[k] for k in fields)
    changed = []
    for old, new in zip(previous["generations"], current["generations"], strict=True):
        identity = {k: v for k, v in new.items() if k != "outcomes"}
        assert all(old[k] == v for k, v in identity.items())
        assert old["outcomes"]["auto"] == new["outcomes"]["auto"]
        before, after = (r["outcomes"]["rational_function"] for r in (old, new))
        if before != after:
            changed.append(dict(**identity, previous=before, current=after))
    return changed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", choices=["auto", "rational_function", "math-verify"])
    parser.add_argument("--restrictions", action="store_true", help="benchmark explicit domain restrictions and variable products")
    parser.add_argument("--previous-python", type=Path, help="optional previous development build for the same controls")
    parser.add_argument("--data", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    cases = restriction_corpus() if args.restrictions else corpus()
    if args.worker:
        if args.worker == "math-verify":
            result = worker("math-verify", cases, 3)
        else:
            from verimath import Verifier, _native
            grade = Verifier(answer_type=args.worker, workers=1, cache_size=0)
            result = worker("verimath", cases, 3, lambda a, b: grade.verify(a, b).equivalent)
            result['native_sha256'] = digest(Path(_native.__file__))
        print(json.dumps(result))
        return
    if args.data is None or args.output is None:
        parser.error("supply --data and --output")
    from verimath import _native
    def run(python, mode):
        cmd = [python, __file__, "--worker", mode]
        if args.restrictions:
            cmd.append("--restrictions")
        return json.loads(subprocess.check_output(cmd, timeout=240))

    runs = {mode: run(sys.executable, mode) for mode in ("auto", "rational_function", "math-verify")}
    if args.previous_python:
        runs["previous_rational_function"] = run(args.previous_python, "rational_function")
    assert runs["rational_function"]["outcomes"] == {"correct": len(cases)}
    data = dict(controls=runs, pairs=len(cases), equal=sum(r[2] for r in cases), timed_sweeps=3,
                corpus_sha256=sha256(json.dumps(cases).encode()).hexdigest(),
                native_sha256=digest(Path(_native.__file__)), development_sample=sample(args.data, args.restrictions),
                python=platform.python_version(), platform=platform.platform(), cpu=platform.processor(),
                dependencies={p: version(p) for p in ("sympy", "pyarrow", "psutil", "latex2sympy2-extended")})
    if args.restrictions:
        previous_report = Path(__file__).with_name("rational-functions-results.json")
        previous = json.loads(previous_report.read_bytes())
        current = data["development_sample"]
        data["changed_generations"] = changed_generations(previous["development_sample"], current)
        current["previous_report_lf_sha256"] = sha256(previous_report.read_text(encoding="utf-8").encode()).hexdigest()
        current["generation_count"] = len(current.pop("generations"))
    args.output.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print({mode: r["outcomes"] for mode, r in runs.items()}, data["development_sample"]["counts"])


if __name__ == "__main__":
    main()
