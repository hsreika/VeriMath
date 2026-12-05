"""Compare boxed-operand extraction on labelled controls and a small pinned replay."""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
import statistics
import subprocess
import sys
from time import perf_counter_ns

from run import peak_memory, stats

HERE = Path(__file__).resolve().parent


def measure(inputs, rounds):
    from verimath import Verifier, _native
    from verimath.openr1 import _choices

    cases, field = inputs
    graders = {}
    def grade(key, answer, kind, choices=None, abs_tol=None):
        policy = (kind, choices, abs_tol)
        if policy not in graders:
            opts = {"choices": choices} if choices else {"answer_type": kind}
            if abs_tol is not None:
                opts["abs_tol"] = abs_tol
            graders[policy] = Verifier(completion=True, cache_size=0, workers=1, **opts)
        return graders[policy].verify(key, answer)

    timings, sweeps = [], []
    for trial in range(rounds + 1):
        outcomes = []
        start = perf_counter_ns()
        for row in cases:
            begin = perf_counter_ns()
            verdict = grade(row["expected"], row["actual"], row.get("answer_type", "auto"),
                            abs_tol=row.get("abs_tol"))
            if trial:
                timings.append(perf_counter_ns() - begin)
            decision = verdict.status
            if verdict.side == "expected":
                decision = "invalid_reference"
            elif decision in ("inconclusive", "parse_failure", "unsupported_expression"):
                decision = "review"
            outcomes.append(decision)
        elapsed = perf_counter_ns() - start
        if trial:
            if outcomes != first:
                raise ValueError("control outcomes changed between sweeps")
            sweeps.append(elapsed)
        else:
            first = outcomes
    natural = []
    for row in field:
        key = row["answer"]
        choices = _choices(row["problem"], key) if row["question_type"] == "MCQ" else None
        natural.extend(grade(key, response, "auto", choices).status for response in row["generations"])
    return dict(version=version("verimath"), native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                controls=outcomes, field=natural, per_pair=stats(timings),
                pairs_per_second=round(len(cases)*1e9/statistics.median(sweeps), 1), peak_process_mib=peak_memory())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", action="store_true")
    parser.add_argument("--baseline-python", type=Path)
    parser.add_argument("--candidate-python", type=Path)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--questions", type=int, default=32,
                        help="number of leading development questions to replay when --shard is supplied (default: 32)")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--rounds", type=int, default=11)
    args = parser.parse_args()
    if args.questions < 1:
        parser.error("--questions must be positive")
    if args.rounds < 1:
        parser.error("rounds must be positive")
    if args.worker:
        print(json.dumps(measure(json.load(sys.stdin), args.rounds)))
        return
    if not (args.baseline_python and args.candidate_python and args.output):
        parser.error("provide both interpreters and an output path")
    fixture = (HERE.parent/"examples/boxed-operands.jsonl").read_bytes()
    cases = [json.loads(s) for s in fixture.splitlines()]
    field, sample = [], {}
    if args.shard:
        from openr1_full import source
        manifest = json.loads((HERE/"openr1-v010-shards.json").read_bytes())
        with args.shard.open("rb") as fp:
            digest = file_digest(fp, "sha256").hexdigest()
        if digest != manifest["shards"][0]["sha256"]:
            raise ValueError("expected development shard zero")
        field = list(islice(source(args.shard, ["problem", "answer", "question_type", "generations"]), args.questions))
        sample = dict(revision=manifest["revision"], shard_sha256=digest, questions=len(field),
                      generations=sum(len(row["generations"]) for row in field))
    data = json.dumps([cases, field]).encode()
    report = dict(corpus_sha256=sha256(fixture.replace(b"\r\n", b"\n")).hexdigest(), rounds=args.rounds,
                  controls=len(cases), platform=platform.platform(), cpu=platform.processor(), python=platform.python_version(),
                  sample=sample, runs={})
    results = {}
    for name, python in [("baseline", args.baseline_python), ("candidate", args.candidate_python)]:
        result = json.loads(subprocess.check_output([python, __file__, "--worker", "--rounds", str(args.rounds)],
                                                    input=data, timeout=120))
        values = result.pop("controls")
        results[name] = result.pop("field")
        counts = Counter()
        corrections = []
        for row, verdict in zip(cases, values, strict=True):
            expect = row["expected_decision"]
            if verdict == expect:
                counts["correct_"+expect] += 1
            else:
                counts[expect+"_graded_"+verdict] += 1
                corrections.append(row["id"])
        report["runs"][name] = dict(**result, outcomes=counts, failed_controls=corrections,
                                    sample_statuses=Counter(results[name]))
    if report["runs"]["candidate"]["failed_controls"]:
        raise ValueError(report["runs"]["candidate"]["failed_controls"])
    locators = [(i,j) for i,row in enumerate(field) for j in range(len(row["generations"]))]
    report["sample_changes"] = [dict(row=i, generation=j, before=a, after=b)
                                for (i,j),a,b in zip(locators, results["baseline"], results["candidate"], strict=True) if a!=b]
    args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
