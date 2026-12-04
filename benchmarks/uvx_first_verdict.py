"""Measure the public README's single-command CLI trial with uv already installed."""
import argparse
import json
import os
from pathlib import Path
import platform
import shlex
import sys
from statistics import median
from tempfile import TemporaryDirectory

from first_verdict import CLI_VERSION, PYPI_INDEX, VERSION, run


def trial(directory, command):
    env = {**os.environ, "UV_NO_CONFIG": "1", "UV_PYTHON_DOWNLOADS": "never",
           "UV_PYTHON": sys.executable, "UV_DEFAULT_INDEX": PYPI_INDEX, "UV_TOOL_DIR": str(directory / "tools"),
           "UV_CACHE_DIR": str(directory / "cache")}
    cold, first = run(command, directory, env=env)
    warm, repeat = run(command, directory, env=env)
    assert json.loads(cold.stdout)["status"] == "equivalent"
    assert json.loads(warm.stdout) == json.loads(cold.stdout)
    # A cached command must also work offline and preserve the grader's exit codes.
    prefix = [command[0], "--offline", *command[1:-2]]
    installed, _ = run([*prefix, "--version"], directory, env=env)
    assert installed.stdout.decode().strip() == f"verimath {CLI_VERSION}"
    for actual, code, status in [("2", 1, "not_equivalent"), ("x/x", 2, "unsupported_expression")]:
        proc, _ = run([*prefix, "1", actual], directory, expected=code, env=env)
        assert json.loads(proc.stdout)["status"] == status
    return {"empty_cache_seconds": first, "repeat_seconds": repeat}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")

    readme = (Path(__file__).resolve().parents[1] / "README.md").read_text(encoding="utf-8")
    line, = (line for line in readme.splitlines() if line.startswith("uvx "))
    command = shlex.split(line)
    assert command == ["uvx", "verimath", "1/2", "0.5"]
    command[1] = f"verimath@{VERSION}"  # Pin the measured release independently of onboarding.
    uv, _ = run(["uvx", "--version"], Path.cwd())
    trials = []
    for index in range(args.trials):
        with TemporaryDirectory() as directory:
            row = trial(Path(directory).resolve(), command)
        trials.append(row)
        print(f"Trial {index + 1}: empty cache {row['empty_cache_seconds']:.3f} s, "
              f"repeat {row['repeat_seconds']:.3f} s; offline version and exit codes passed.", flush=True)
    report = {"command": " ".join(command), "uv": uv.stdout.decode().strip(), "python": platform.python_version(),
              "platform": platform.platform(), "architecture": platform.machine(), "trials": trials,
              "median_seconds": {k: median(row[k] for row in trials) for k in trials[0]}}
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
