"""Replay list-valued answer keys through installed command-line graders."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from accepted_answers import DROP_SHA, check_annotations, numeric_rows
from gsm8k import FILES, load_data


def write_rows(path, rows):
    with path.open("w", encoding="utf8", newline="\n") as f:
        for row in rows:
            f.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n")
    return path


def run(exe, *args, code=0):
    proc = subprocess.run([exe, "-I", "-m", "verimath", *args], capture_output=True, timeout=120)
    assert proc.returncode == code, (proc.returncode, proc.stderr[:800])
    return proc.stdout, proc.stderr


def drop(work, rows, baseline):
    scalar = write_rows(work/"scalar.jsonl", (dict(id=q, expected=v[0], actual=v[-1]) for _, q, v in rows))
    many = write_rows(work/"many.jsonl", (dict(id=q, expected=v[:-1], actual=v[-1]) for _, q, v in rows))
    cases = {
        "baseline_scalar": (baseline, "batch", scalar),
        "candidate_scalar": (sys.executable, "batch", scalar),
        "array_1_worker": (sys.executable, "batch", many),
        "array_4_workers": (sys.executable, "batch", "--workers", "4", many),
    }
    outputs = {name: run(*cmd) for name, cmd in cases.items()}
    assert outputs["baseline_scalar"] == outputs["candidate_scalar"]
    assert outputs["array_1_worker"] == outputs["array_4_workers"]
    positions = Counter()
    for line, ((_, qid, values), out) in enumerate(zip(rows, outputs["array_1_worker"][0].splitlines(), strict=True), 1):
        row = json.loads(out)
        actual = Fraction(values[-1])
        idx = next((i for i, v in enumerate(values[:-1], 1) if Fraction(v) == actual), None)
        assert (row["id"], row["line"], row["reference_index"]) == (qid, line, idx or 1)
        assert row["result"]["status"] == ("equivalent" if idx else "not_equivalent")
        if idx is not None:
            positions[idx] += 1
    trials = {name: [] for name in cases}
    names = list(cases)
    for cycle in range(8):
        for name in names[cycle % 4:] + names[:cycle % 4]:
            start = perf_counter_ns()
            observed = run(*cases[name])
            elapsed = (perf_counter_ns()-start)/1e6
            assert observed == outputs[name]
            trials[name].append(elapsed)
    return dict(rows=len(rows), first_match_counts=dict(sorted(positions.items())),
                input_sha256={p.stem: sha256(p.read_bytes()).hexdigest() for p in (scalar, many)},
                output_sha256={k: sha256(v[0]).hexdigest() for k, v in outputs.items()},
                median_ms={k: median(v) for k,v in trials.items()}, trials_ms=trials)


def audit(work, rows):
    selected = check_annotations(rows)
    samples = [dict(id=q["id"], expected=q["submitted"], actual=value, is_correct=Fraction(value)==q["reviewed"])
               for q in selected for value in q["submitted"]]
    path = work/"audit.jsonl"
    issues, summary = run(sys.executable, "check-labels", write_rows(path, samples), code=1)
    wrong = list(map(json.loads, issues.splitlines()))
    assert json.loads(summary)["counts"] == {"false_accept": 4, "correct_accept": 4}
    for row in wrong:
        original = samples[row["line"]-1]
        assert not original["is_correct"] and original["expected"][row["reference_index"]-1] == original["actual"]
    for row in samples:
        row["expected"] = [str(next(q["reviewed"] for q in selected if q["id"]==row["id"]))]
    clean, repaired = run(sys.executable, "check-labels", write_rows(path, samples))
    assert not clean and json.loads(repaired)["counts"] == {"correct_reject": 4, "correct_accept": 4}
    return dict(original=json.loads(summary), repaired=json.loads(repaired),
                wrong_keys=[dict(id=r["id"], reference_index=r["reference_index"]) for r in wrong])


def gsm8k(work, directory, baseline):
    inputs = load_data(directory)
    path = write_rows(work/"gsm8k.jsonl", (dict(expected=["#### -999999999", key], actual=text)
                                          for key, text, _, _ in inputs))
    stdout, stderr = run(sys.executable, "batch", "--gsm8k", "--workers", "4", path)
    digest = sha256()
    for (_, _, _, truth), raw in zip(inputs, stdout.splitlines(), strict=True):
        row = json.loads(raw)
        v = row["result"]
        decision = {"equivalent": True, "not_equivalent": False}.get(v["status"])
        assert decision is truth
        fields = [row["reference_index"], v["status"], decision, v["message"], v["side"], v["offset"], v["witness"]]
        digest.update((json.dumps(fields) + "\n").encode())
    # Run the previous wheel's public Python API against the same pinned inputs.
    previous = json.loads(subprocess.check_output([baseline, Path(__file__).with_name("shared_candidate.py"),
                                                   "--replay-prepared", directory]))
    assert digest.hexdigest() == previous["verdict_sha256"] and json.loads(stderr)["statuses"] == previous["statuses"]
    return dict(rows=len(inputs), **previous)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("drop_dev", type=Path)
    parser.add_argument("gsm8k_directory", type=Path)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    rows, _ = numeric_rows(args.drop_dev)
    baseline = args.baseline_python.resolve()
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        report = dict(platform=platform.platform(), processor=platform.processor(), python=platform.python_version(),
                      baseline=run(baseline, "--version")[0].decode().strip(),
                      candidate=run(sys.executable, "--version")[0].decode().strip(),
                      drop_sha256=DROP_SHA, gsm8k_source_sha256=FILES, drop=drop(work, rows, baseline),
                      audit=audit(work, rows), gsm8k=gsm8k(work, args.gsm8k_directory, baseline))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print("DROP batch medians (ms):", {k: round(v, 2) for k,v in report["drop"]["median_ms"].items()})
    print("DROP matches by key:", report["drop"]["first_match_counts"])
    print("Passage review:", report["audit"]["original"]["counts"], "after correction:", report["audit"]["repaired"]["counts"])
    print("GSM8K results matching the previous Python API:", report["gsm8k"]["rows"])


if __name__ == "__main__":
    main()
