"""Check ordered public CLI output and measure elapsed time and resident memory as worker count changes."""
import argparse
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory, TemporaryFile
from time import monotonic, perf_counter_ns, sleep

import psutil

HERE = Path(__file__).resolve().parent


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def run(command, source, dest, *, memory=False):
    peak = 0
    with dest.open("wb") as out, TemporaryFile() as err:
        start = perf_counter_ns()
        with subprocess.Popen([*command, str(source)], stdout=out, stderr=err) as child:
            if memory:
                process = psutil.Process(child.pid)
                deadline = monotonic() + 120
                while child.poll() is None:
                    if monotonic() >= deadline:
                        child.kill()
                        raise RuntimeError("memory measurement timed out")
                    try:
                        # On Windows a venv python.exe can launch the actual interpreter
                        # as a child. Sample individual RSS without summing shared pages.
                        for participant in [process, *process.children(recursive=True)]:
                            try:
                                peak = max(peak, participant.memory_info().rss)
                            except psutil.NoSuchProcess:
                                pass
                    except psutil.NoSuchProcess:
                        break
                    sleep(0.005)
            try:
                child.wait(timeout=120)
            except subprocess.TimeoutExpired:
                child.kill()
                raise
            elapsed = perf_counter_ns() - start
        err.seek(0)
        summary = err.read()
    if child.returncode not in (0, 2):
        raise RuntimeError(summary.decode(errors="replace"))
    # A digest also checks row order, diagnostic fields, review order and line samples.
    evidence = (child.returncode, digest(dest), hashlib.sha256(summary).hexdigest())
    return evidence, json.loads(summary), elapsed, peak


def measure(commands, source, dest, reference, rows):
    names = list(commands)
    samples = {name: [] for name in names}
    for i in range(12):
        shift = i % len(names)
        for name in names[shift:] + names[:shift]:
            observed, _, elapsed, _ = run(commands[name], source, dest)
            assert observed == reference, name
            if i:
                samples[name].append(elapsed)
    stats = {}
    for name, times in samples.items():
        stats[name] = dict(median_ms=median(times)/1e6, p95_ms=max(times)/1e6,
                           rows_per_second=rows * 1e9 / median(times), samples_ns=times)
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path, nargs=3, help="RC28 OpenR1 JSONL exports from shards 0, 1 and 19")
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--candidate-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    runtimes = []
    cmds = {}
    for name, python, rev in [("rc28", args.baseline_python, 28), ("rc29", args.candidate_python, 29)]:
        # Resolving a venv symlink on Unix would launch the base interpreter.
        python = python.absolute()
        cmd = [str(python), "-Im", "verimath"]
        actual = subprocess.check_output([*cmd, "--version"], text=True).strip()
        if actual != f"verimath 0.1.0-rc.{rev}":
            raise ValueError(f"{python} must have RC{rev} installed, found {actual}")
        runtimes.append(subprocess.check_output([str(python), "-V"], text=True).strip())
        cmds[name] = [*cmd, "batch", "--completion", "--review"]
    assert runtimes[0] == runtimes[1]
    commands = {"rc28": cmds["rc28"], "rc29_default": cmds["rc29"]}
    for n in (2, 4, 8, 16):
        commands[f"rc29_w{n}"] = [*cmds["rc29"], "--workers", str(n)]
    contract = json.loads((HERE / "markdown-answers-results.json").read_bytes())
    field = []
    with TemporaryDirectory() as directory:
        dest = Path(directory, "verdicts.jsonl")
        for path, original in zip(args.inputs, contract["field"], strict=True):
            assert digest(path) == original["input_sha256"]
            reference, summary, _, _ = run(commands["rc28"], path, dest)
            assert reference[1] == original["verdicts_sha256"]
            assert {k: v for k, v in summary.items() if k != "review"} == original["candidate"]
            for name, cmd in commands.items():
                observed, _, _, _ = run(cmd, path, dest)
                assert observed == reference, (path, name)
            field.append(dict(shard=original["shard"], rows=summary["rows"], bytes=path.stat().st_size,
                              input_sha256=original["input_sha256"], verified=reference,
                              review_groups=len(summary["review"])))
        reference = tuple(field[0]["verified"])
        timing = measure(commands, args.inputs[0], dest, reference, field[0]["rows"])
        for name, cmd in commands.items():
            observed, _, _, peak = run(cmd, args.inputs[0], dest, memory=True)
            assert observed == reference and peak > 0
            timing[name]["sampled_peak_rss_mib"] = peak / 2**20
        small = HERE.parent / "examples/answers.jsonl"
        reference, summary, _, _ = run(commands["rc28"], small, dest)
        short = {k:commands[k] for k in ("rc28","rc29_default","rc29_w4")}
        tiny = measure(short, small, dest, reference, summary["rows"])
    report = dict(dataset=contract["dataset"], revision=contract["revision"], python=runtimes[0],
                  platform=platform.platform(), psutil=version("psutil"), field=field,
                  full_shard=timing, four_rows=tiny, small_input_sha256=digest(small))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(f"{sum(x['rows'] for x in field):,} ordered verdicts and three review reports matched RC28 at every worker count.")
    for k,r in timing.items():
        print(f"{k:13} {r['median_ms']:7.2f} ms median  {r['p95_ms']:7.2f} ms p95  "
              f"{r['rows_per_second']:8,.0f} rows/s  {r['sampled_peak_rss_mib']:5.1f} MiB sampled RSS")


if __name__ == "__main__":
    main()
