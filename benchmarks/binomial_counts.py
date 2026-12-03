"""Replay three pinned OpenR1 shards and compare integer grading on reviewed counting questions."""
import argparse
from hashlib import file_digest
from importlib.metadata import version
import json
from math import comb
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from sympy.parsing.latex import parse_latex
from verimath import Verifier


# Shard, physical line, independently transcribed reference and submitted values.
# Shards 1 and 19 contain different model replies to the same alternating-sequences problem.
TRIANGLES = comb(100, 3) + 4 * comb(100, 4) + 5 * comb(100, 5) + comb(100, 6)
COUNTS = {
    (0, 4878): (comb(2038, 25), comb(2038, 25)),
    (1, 3429): (32 * comb(20, 5), 496128),
    (1, 5842): (1 + 9 * 2016 * 2017 // 2, comb(2026, 10) - 2016),
    (1, 7773): (TRIANGLES, TRIANGLES),
    (19, 460): (32 * comb(20, 5), 496128),
    (19, 2522): (comb(1996, 4), comb(1996, 4)),
    (19, 8204): (comb(2015, 5), comb(2015, 5)),
    (19, 9922): (comb(6, 3), 20),
}


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def batch(exe, source, output):
    with output.open("wb") as stream:
        run = subprocess.run([str(exe), "-Im", "verimath", "batch", "--workers", "4", str(source)],
                             stdout=stream, stderr=subprocess.PIPE, timeout=180)
    if run.returncode not in (0, 2):
        raise RuntimeError(run.stderr.decode())
    summary = json.loads(run.stderr)
    assert summary["invalid_records"] == 0
    return summary


def submitted(text):
    _, marker, tail = text.rpartition(r"\boxed{")
    assert marker
    depth = 1
    for i, char in enumerate(tail):
        depth += (char == "{") - (char == "}")
        if not depth:
            assert tail[i + 1:].strip() in (r"\]", r"\).", "$$")
            return tail[:i]
    raise ValueError("Incomplete box")


def exact(formula):
    value = parse_latex(formula, strict=True).doit()
    assert value.is_Integer and value >= 0
    return int(value)


def measure(pairs):
    grader = Verifier(answer_type="count", cache_size=0)
    methods = {
        "verimath": lambda a, b: grader.verify(a, b).equivalent,
        "sympy_antlr": lambda a, b: exact(a) == exact(b),
    }
    samples = {name: [] for name in methods}
    for trial in range(12):
        order = list(methods) if trial % 2 == 0 else list(reversed(methods))
        for name in order:
            method = methods[name]
            # Use more native repetitions so short samples exceed timer noise.
            repetitions = 100 if name == "verimath" else 1
            start = perf_counter_ns()
            for _ in range(repetitions):
                outcomes = [method(a, b) for a, b, _ in pairs]
            elapsed = (perf_counter_ns() - start) / (len(pairs) * repetitions * 1000)
            assert outcomes == [label for _, _, label in pairs]
            if trial:
                samples[name].append(elapsed)
    return {name: dict(median_us=median(s), trial_mean_us=s) for name, s in samples.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", nargs=3, type=Path)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    pins = json.loads(Path(__file__).with_name("parallel-jsonl-results.json").read_bytes())
    grader = Verifier(answer_type="count", completion=True)
    default = Verifier(completion=True)
    field, reviews, pairs = [], [], []
    baseline = subprocess.check_output([str(args.baseline_python), "-Ic",
        "from importlib.metadata import version; print(version('verimath'))"], text=True).strip()
    with TemporaryDirectory() as temp:
        root = Path(temp)
        for source, pin in zip(args.inputs, pins["field"], strict=True):
            assert digest(source) == pin["input_sha256"]
            a, b = root / "baseline", root / "candidate"
            old = batch(args.baseline_python, source, a)
            assert old == batch(sys.executable, source, b)
            output_hash = digest(b)
            assert digest(a) == output_hash and old["rows"] == pin["rows"]
            field.append(dict(shard=pin["shard"], rows=old["rows"], input_sha256=pin["input_sha256"],
                              default_output_sha256=output_hash))
            with source.open("rb") as rows, b.open("rb") as defaults:
                for line, (raw, verdict) in enumerate(zip(rows, defaults, strict=True), 1):
                    location = (pin["shard"], line)
                    if location not in COUNTS:
                        if location == (19, 7019):
                            vector = json.loads(raw)
                            assert default.verify(vector["expected"], "3").equivalent is None
                            assert default.verify(vector["expected"], vector["actual"]).equivalent is None
                        continue
                    row = json.loads(raw)
                    assert json.loads(verdict)["result"]["status"] == "unsupported_expression"
                    key, answer = row["expected"], submitted(row["actual"])
                    target, actual = COUNTS[location]
                    assert (exact(key), exact(answer)) == (target, actual)
                    result = grader.verify(key, row["actual"])
                    assert result.equivalent is (target == actual)
                    assert grader.verify(key, str(target + 1)).equivalent is False
                    pairs.extend([(key, answer, target == actual), (key, str(target + 1), False)])
                    reviews.append(dict(shard=pin["shard"], line=line, id=row["id"], key=key, answer=answer,
                                        target=str(target), actual=str(actual), status=result.status))
    assert len(reviews) == len(COUNTS)
    timings = measure(pairs)
    report = dict(dataset=pins["dataset"], revision=pins["revision"], field=field, reviewed=reviews,
                  baseline=baseline, verimath=version("verimath"), python=platform.python_version(),
                  platform=platform.platform(), processor=platform.processor(), sympy=version("sympy"),
                  antlr=version("antlr4-python3-runtime"), pairs=len(pairs), timings=timings)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"{sum(part['rows'] for part in field):,} default outputs identical; {len(reviews)} count responses reviewed")
    for name, run in timings.items():
        print(f"{name} median {run['median_us']:.2f} us/pair on {len(pairs)} extracted pairs")


if __name__ == "__main__":
    main()
