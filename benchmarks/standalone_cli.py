"""Exercise the extracted CLI, optionally comparing process latency and full OpenR1 output with a wheel."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shutil
from statistics import median
import subprocess
import tarfile
from tempfile import TemporaryDirectory
from time import perf_counter_ns


ROOT = Path(__file__).resolve().parents[1]
EXE = "verimath.exe" if os.name == "nt" else "verimath"


def digest(path):
    h = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def invoke(command, work, args, code=0, **kwargs):
    # Full executable paths. The graded program cannot find Cargo or Python on PATH.
    proc = subprocess.run([*command, *args], cwd=work, env={**os.environ, "PATH": ""},
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=180, **kwargs)
    if proc.returncode != code:
        raise RuntimeError(f"{args}: expected exit {code}, got {proc.returncode}: {proc.stderr[:500]!r}")
    return proc


def smoke(archive, work):
    expected_files = {EXE, "LICENSE", "THIRD-PARTY-NOTICES.txt", "answers.jsonl"}
    if archive.name.endswith(".tar.gz"):
        with tarfile.open(archive, "r:gz") as bundle:
            names = []
            for member in bundle:
                if member.isdir() and member.name == ".":
                    continue
                name = member.name.removeprefix("./")
                if not member.isfile() or name not in expected_files or name in names:
                    raise ValueError(f"unexpected CLI archive member: {member.name!r}")
                names.append(name)
            assert set(names) == expected_files
        subprocess.run(["tar", "-xzf", archive, "-C", work], check=True)
    else:
        shutil.unpack_archive(archive, work, format="zip")
    assert {p.name for p in work.iterdir()} == expected_files
    for name in ("LICENSE", "THIRD-PARTY-NOTICES.txt", "answers.jsonl"):
        # A Windows checkout can use CRLF. Compare the distributed text.
        source = ROOT / ("examples" if name == "answers.jsonl" else "") / name
        assert (work / name).read_text(encoding="utf8") == source.read_text(encoding="utf8")
    cli = [work / EXE]
    version = invoke(cli, work, ["--version"]).stdout.decode().strip()
    assert archive.name.startswith("verimath-cli-" + version.removeprefix("verimath ") + "-")
    for a, b, code, status in [("1/2", ".5", 0, "equivalent"), ("1", "2", 1, "not_equivalent"),
                               ("1", "x/x", 2, "unsupported_expression")]:
        assert json.loads(invoke(cli, work, [a, b], code).stdout)["status"] == status
    sample = invoke(cli, work, ["batch", "--completion", "answers.jsonl"])
    expected = [("fraction", "equivalent"), ("endpoint", "not_equivalent"),
                ("exam-17", "equivalent"), ("exam-18", "unsupported_expression")]
    assert [(r["id"], r["result"]["status"]) for r in map(json.loads, sample.stdout.splitlines())] == expected
    corpus = json.loads((ROOT / "fixtures/contract.json").read_bytes())
    inputs = b"".join(json.dumps(dict(id=i, expected=r["expected"], actual=r["actual"],
                                      completion=r["completion"])).encode() + b"\n" for i, r in enumerate(corpus))
    result = invoke(cli, work, ["batch", "--workers", "4"], 2, input=inputs)
    assert [(row["id"], row["result"]["status"]) for row in map(json.loads, result.stdout.splitlines())] == [
        (i, r["status"]) for i, r in enumerate(corpus)]
    assert json.loads(result.stderr)["statuses"] == dict(Counter(r["status"] for r in corpus))
    return dict(version=version, contract_rows=len(corpus), sample_rows=len(expected))


def latency(commands, work, args, code, trials):
    samples = {name: [] for name in commands}
    expected = None
    for trial in range(trials + 1):
        names = list(commands)
        for name in (names if trial % 2 == 0 else reversed(names)):
            start = perf_counter_ns()
            run = invoke(commands[name], work, args, code)
            elapsed = (perf_counter_ns() - start) / 1e6
            observed = run.stdout, run.stderr
            if expected is None:
                expected = observed
            assert observed == expected
            if trial:
                samples[name].append(elapsed)
    return {k: dict(median_ms=median(v), trial_ms=v) for k, v in samples.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--python", type=Path, help="installed wheel interpreter for the same VeriMath revision")
    parser.add_argument("--shards", type=Path, nargs=3, help="pinned first-generation exports for shards 0, 1, 19")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.shards and not args.python:
        parser.error("--shards requires --python")
    archive = args.archive.resolve()
    with TemporaryDirectory(prefix="verimath-cli-") as tmp:
        work = Path(tmp)
        report = smoke(archive, work)
        print(f"{report['version']}: {report['contract_rows']} contract rows and four example rows passed")
        report.update(platform=platform.platform(), processor=platform.processor(), archive=archive.name,
                      archive_bytes=archive.stat().st_size, archive_sha256=digest(archive),
                      executable_bytes=(work / EXE).stat().st_size)
        if args.python:
            methods = {"standalone": [work / EXE], "wheel": [args.python.resolve(), "-Im", "verimath"]}
            assert invoke(methods["wheel"], work, ["--version"]).stdout.decode().strip() == report["version"]
            report["first_verdict"] = latency(methods, work, ["1/2", ".5"], 0, 11)
            print("Median process start through verdict (ms):",
                  {k: round(v["median_ms"], 2) for k, v in report["first_verdict"].items()})
        if args.shards:
            pins = json.loads((ROOT / "benchmarks/binomial-counts-results.json").read_bytes())
            report.update(dataset=pins["dataset"], revision=pins["revision"], field=[])
            for index, (path, pin) in enumerate(zip(args.shards, pins["field"], strict=True)):
                assert digest(path) == pin["input_sha256"]
                flags = ["batch", "--workers", "4", str(path.resolve())]
                for method in methods.values():
                    run = invoke(method, work, flags, 2)
                    assert sha256(run.stdout).hexdigest() == pin["default_output_sha256"]
                    assert json.loads(run.stderr)["rows"] == pin["rows"]
                if index == 0:
                    report["full_shard"] = latency(methods, work, flags, 2, 7)
                report["field"].append(pin)
            print("Identical field verdicts:", sum(p["rows"] for p in report["field"]))
            print("Median full shard (ms):", {k: round(v["median_ms"], 2) for k, v in report["full_shard"].items()})
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
