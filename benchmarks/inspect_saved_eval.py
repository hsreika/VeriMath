"""Rescore the 24 reviewed OpenR1 integer completions with two installed Inspect scorers."""
import argparse
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
from time import perf_counter_ns

from inspect_ai import Task, eval as run_eval, score
from inspect_ai.dataset import Sample
from inspect_ai.log import read_eval_log
from inspect_ai.model import ModelOutput
from inspect_ai.scorer import accuracy, exact, math as inspect_math
from inspect_ai.solver import solver

from openr1_integers import HERE, SHARD_SHA256, describe, integers, shard_rows
from verimath.inspect_ai import math_answer


def reviewed_rows(shard):
    with shard.open("rb") as source:
        digest = sha256()
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    if digest.hexdigest() != SHARD_SHA256:
        raise ValueError("unexpected source shard")
    manifest = json.loads((HERE / "openr1-integers.json").read_text())
    needed = {r["index"]: r for r in manifest["rows"] if not r["withheld"]}
    samples, outputs, labels = [], {}, {}
    for index, row in enumerate(shard_rows(shard)):
        saved = needed.pop(index, None)
        if saved is None:
            continue
        gen = saved["generation"]
        answer = row["generations"][gen]
        values = integers(row["answer"], answer)
        if values is None or describe(index, row, gen, values) != saved:
            raise ValueError(f"row {index} differs from the reviewed pair")
        uid = saved["uuid"]
        samples.append(Sample(id=uid, input=uid, target=row["answer"]))
        outputs[uid] = answer
        labels[uid] = "C" if values[0] == values[1] else "I"
        if not needed:
            break
    assert len(labels) == 24 and list(labels.values()).count("C") == 12
    return samples, outputs, labels


def replay(saved):
    @solver
    def recorded_answers():
        async def solve(state, generate):
            state.output = ModelOutput.from_content("mockllm/model", saved[state.sample_id])
            return state
        return solve
    return recorded_answers()


def measure(log, scorer, labels):
    start = perf_counter_ns()
    graded = score(log, scorer, metrics=[accuracy()], model="mockllm/model",
                   action="overwrite", display="none")
    elapsed = (perf_counter_ns() - start) / 1e6
    summary = graded.results.scores[-1]
    grades = {s.id: s.scores[summary.name].value for s in graded.samples}
    assert grades.keys() == labels.keys()
    assert all(s.error is None for s in graded.samples)
    counts = {"scored": summary.scored_samples, "unscored": summary.unscored_samples,
              "accuracy": summary.metrics["accuracy"].value,
              "agreed_with_review": sum(grades[k] == v for k, v in labels.items())}
    return elapsed, counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("log_dir", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    samples, outputs, labels = reviewed_rows(args.shard)
    task = Task(dataset=samples, solver=replay(outputs), scorer=exact(), name="reviewed-integers")
    original, = run_eval(task, model="mockllm/model", log_dir=str(args.log_dir), display="none")
    assert original.status == "success", original.error
    log = read_eval_log(original.location)
    assert {s.id: s.output.completion for s in log.samples} == outputs
    print("Saved 24 original completions; 12 reviewed matches and 12 mismatches.", flush=True)
    # Both scorers get the same metric and one warm-up. Measured order alternates.
    engines = {"verimath": math_answer(), "inspect_math": inspect_math()}
    counts = {name: measure(log, engine, labels)[1] for name, engine in engines.items()}
    timings = {name: [] for name in engines}
    for repeat in range(9):
        for name in (list(engines) if repeat % 2 == 0 else reversed(engines)):
            elapsed, scored = measure(log, engines[name], labels)
            assert scored == counts[name]
            timings[name].append(round(elapsed, 3))
    report = {"packages": {k: version(k) for k in ("verimath", "inspect-ai", "sympy", "pyarrow")},
              "python": platform.python_version(), "platform": platform.platform(),
              "source_shard_sha256": SHARD_SHA256, "samples": len(labels),
              "results": {k: {**counts[k], "elapsed_ms": v, "median_ms": median(v)}
                          for k, v in timings.items()}}
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for name, result in report["results"].items():
        print(f"{name}: {result['agreed_with_review']}/24 agreed with review, "
              f"{result['scored']} scored, {result['unscored']} unscored, "
              f"median {result['median_ms']:.2f} ms per saved evaluation")


if __name__ == "__main__":
    main()
