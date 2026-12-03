"""Compare installed graders on every released GSM8K model solution. Python 3.11+."""
import argparse
from collections import Counter
from decimal import Decimal
from functools import lru_cache
import hashlib
from importlib.metadata import version
import json
import logging
from math import ceil
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from time import perf_counter_ns

REV = "3101c7d5072418e28b9008a6636bde82a006892c"
FILES = {"test.jsonl": "3730d312f6e3440559ace48831e51066acaca737f6eabec99bccb9e4b3c39d14",
         "example_model_solutions.jsonl": "4bc62db838f8418365d51c627bd66294cbdca9fb7f01519cb13f0dce8c51580b"}
MODELS = ("6b_finetuning", "6b_verification", "175b_finetuning", "175b_verification")
NUMBER = r"[+-]?(?:(?:[0-9]+|[0-9]{1,3}(?:,[0-9]{3})+)(?:\.[0-9]+)?|\.[0-9]+)"
MARKED = re.compile(rf"(?:####|A:)[ \t]+({NUMBER})")
EARLIER_MARKER = re.compile(r"(?m)^[^\S\n]*(?:####|A:)(?:[ \t]|\r?$)")
# Match the published dataset.py expression, including its prefix and string-equality behavior.
SOURCE_NUMBER = re.compile(r"#### (\-?[0-9\.\,]+)")
CONTROL = [
    ("#### 1200", "scratch\nA: +1,200.00", True),
    ("#### 1", "#### 1.00000001", False),
    ("#### -2", "A: -2.000", True),
    ("#### 7", "A: 7/14", None),
    ("#### 8", "#### 7\nA: 8", None),
    ("#### 8", "#### 8\n#### 7", None),
    ("#### 100", "A: 1,00", None),
    ("#### 5", "I considered 5.", None),
    ("#### 2", "#### 2 or 3", None),
]


def payload(text):
    text = text.rstrip()
    start = text.rfind("\n") + 1
    if ((text.find("####", 0, start) >= 0 or text.find("A:", 0, start) >= 0)
            and EARLIER_MARKER.search(text, 0, start)):
        return None
    match = MARKED.fullmatch(text[start:].strip())
    return match[1].replace(",", "") if match else None


def load_data(directory):
    data = []
    for name, sha in FILES.items():
        raw = (directory / name).read_bytes()
        if hashlib.sha256(raw).hexdigest() != sha:
            raise ValueError(f"unexpected {name} bytes")
        data.append([json.loads(row) for row in raw.splitlines()])
    rows = []
    for ref, responses in zip(*data, strict=True):
        assert ref["question"] == responses["question"]
        key = ref["answer"]
        expected = Decimal(payload(key))
        assert expected == Decimal(payload(responses["ground_truth"]))
        for model in MODELS:
            candidate = responses[model]
            text, label = candidate["solution"], candidate["is_correct"]
            assert type(label) is bool
            submitted = payload(text)
            truth = None if submitted is None else Decimal(submitted) == expected
            if truth is not None:
                assert truth == label
            rows.append((key, text, label, truth))
    assert len(rows) == 1319 * 4
    return rows


def grader(engine):
    if engine == "rc30" or engine.startswith("candidate"):
        from verimath import Verifier
        if engine == "rc30":
            assert version("verimath") == "0.1.0rc30"
            verifier = Verifier(completion=True, cache_size=32)
            key = lru_cache(32)(payload)
            return lambda pairs: [verifier.verify(key(a), b).equivalent for a, b in pairs]
        workers = 4 if engine == "candidate-batch4" else 1
        verifier = Verifier(extraction="gsm8k", cache_size=32, workers=workers)
        if engine == "candidate":
            return lambda pairs: [verifier.verify(a, b).equivalent for a, b in pairs]
        def batch(pairs):
            return [r.equivalent for start in range(0, len(pairs), 128)
                    for r in verifier.verify_batch(pairs[start:start+128])]
        return batch

    if engine == "decimal":
        key = lru_cache(32)(lambda text: Decimal(payload(text)))
        def one(a, b):
            value = payload(b)
            return key(a) == Decimal(value) if value is not None else None
    elif engine == "source-rule":
        def extract(text):
            match = SOURCE_NUMBER.search(text)
            return match[1].replace(",", "") if match else "[invalid]"
        key = lru_cache(32)(extract)
        def one(a, b):
            return key(a) == extract(b)
    else:
        from math_verify import ExprExtractionConfig, parse, verify
        numeric = engine.endswith("-numeric")
        def number(text):
            return parse(text, extraction_config=[ExprExtractionConfig()], parsing_timeout=None)
        key = lru_cache(32)(lambda text: number(payload(text)))
        def one(a, b):
            if numeric:
                value = payload(b)
                if value is None:
                    return None
                candidate = number(value)
            else:
                candidate = parse(b, parsing_timeout=None)
            return bool(verify(key(a), candidate, timeout_seconds=None)) if candidate else None
    return lambda pairs: [one(a, b) for a, b in pairs]


def worker(args):
    logging.disable(logging.CRITICAL)
    rows = load_data(args.data)
    pairs = [(a, b) for a, b, _, _ in rows]
    checks = [(a, b) for a, b, _ in CONTROL]
    if args.worker == "source-rule":
        # Give dataset.py its native marker outside all timers.
        pairs = [(a, re.sub(r"(?m)^A: ", "#### ", b)) for a, b in pairs]
        checks = [(a, re.sub(r"(?m)^A: ", "#### ", b)) for a, b in checks]
    grade = grader(args.worker)
    outcomes = grade(pairs)
    counts, per_model, differences = Counter(), {m: Counter() for m in MODELS}, []
    for i, (result, (_, _, label, protocol)) in enumerate(zip(outcomes, rows, strict=True)):
        model = MODELS[i % 4]
        status = ("abstained" if result is None else
                  "matched_label" if result == label else "false_credit" if result else "false_rejection")
        counts[status] += 1
        per_model[model][status] += 1
        if result != protocol:
            differences.append([i // 4 + 1, model, result, protocol])
    controls = grade(checks)
    if args.worker.startswith("candidate") or args.worker == "decimal":
        assert not differences and controls == [c for _, _, c in CONTROL]
    # Four model outputs per question, every eleventh question in source order.
    indices = [i for i in range(len(rows)) if (i // 4) % 11 == 0]
    sample = [pairs[i] for i in indices]
    truth = [outcomes[i] for i in indices]
    assert grade(sample) == truth
    ns = []
    for _ in range(11):
        start = perf_counter_ns()
        got = grade(sample)
        elapsed = perf_counter_ns() - start
        assert got == truth
        ns.append(elapsed)
    return dict(counts=counts, per_model=per_model, controls=controls,
                protocol_disagreements=len(differences), first_disagreements=differences[:10],
                verdict_sha256=hashlib.sha256(bytes(2 if v is None else int(v) for v in outcomes)).hexdigest(),
                rows_timed=len(sample), samples_ns=ns, median_ms=median(ns)/1e6,
                p95_ms=sorted(ns)[ceil(.95*len(ns))-1]/1e6)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path, help="directory containing the two original JSONL files")
    parser.add_argument("--baseline-python", type=Path, help="Python with public RC30 installed")
    parser.add_argument("--candidate-python", type=Path, help="Python with a GSM8K-capable VeriMath installation")
    parser.add_argument("--math-verify-src", type=Path, help="also measure an upstream comparison checkout")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--worker", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        if args.math_verify_src:
            checkout = args.math_verify_src.absolute() / "src"
            sys.path.insert(0, str(checkout))
            import math_verify
            assert Path(math_verify.__file__).resolve().is_relative_to(checkout.resolve())
        print(json.dumps(worker(args)))
        return
    if not (args.candidate_python and args.output):
        parser.error("--candidate-python and --output are required")
    rows = load_data(args.data)
    drivers = {"rc30": args.baseline_python} if args.baseline_python else {}
    drivers.update(dict.fromkeys(("candidate", "candidate-batch1", "candidate-batch4"), args.candidate_python))
    drivers.update(dict.fromkeys(("source-rule", "decimal", "math-verify-raw", "math-verify-numeric"), Path(sys.executable)))
    candidate_version = subprocess.check_output([args.candidate_python.absolute(), "-c",
        "from importlib.metadata import version; print(version('verimath'))"], text=True).strip()
    candidate_label = candidate_version.removeprefix("0.1.0") if candidate_version.startswith("0.1.0rc") else candidate_version
    engines = {}
    if args.math_verify_src:
        drivers["upstream-numeric"] = Path(sys.executable)
    runtime = subprocess.check_output([sys.executable, "-V"], text=True).strip()
    for name, exe in drivers.items():
        assert subprocess.check_output([exe.absolute(), "-V"], text=True).strip() == runtime
        command = [str(exe.absolute()), str(Path(__file__).resolve()), str(args.data.absolute()), "--worker", name]
        if name == "upstream-numeric":
            command += ["--math-verify-src", str(args.math_verify_src)]
        proc = subprocess.run(command, check=True, capture_output=True, text=True, timeout=240)
        result = json.loads(proc.stdout)
        label = name.replace("candidate", candidate_label)
        engines[label] = result
        print(f"{label:20} {result['median_ms']:8.2f} ms    {result['counts']}", flush=True)
    stats = Counter("unmarked_or_invalid" if t is None else "match" if t else "different" for _, _, _, t in rows)
    report = dict(revision=REV, input_sha256=FILES, questions=len(rows)//4, generations=len(rows),
                  protocol_labels=stats, archive_correct=sum(r[2] for r in rows),
                  controls=[{"key": a, "candidate": b, "expected": v} for a,b,v in CONTROL],
                  python=runtime, platform=platform.platform(),
                  versions={"verimath": candidate_version, **{n: version(n) for n in
                            ("math-verify", "latex2sympy2-extended", "sympy")}},
                  engines=engines)
    if args.math_verify_src:
        report["upstream_commit"] = subprocess.check_output(["git", "-C", args.math_verify_src,
                                                              "rev-parse", "HEAD"], text=True).strip()
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
