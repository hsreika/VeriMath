"""Compare fresh Node and native Rust processes on the four published GSM8K model runs."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import platform
import shutil
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter

from gsm8k import FILES, MODELS, REV, load_data

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dataset", type=Path, help="directory with the two pinned GSM8K JSONL files")
    parser.add_argument("native", type=Path, help="release-mode verimath executable")
    parser.add_argument("--module-dir", type=Path, default=ROOT / "dist/node",
                        help="built or installed verimath-node directory")
    parser.add_argument("--trials", type=int, default=7)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    with TemporaryDirectory() as tmp:
        project = Path(tmp)
        shutil.copytree(args.module_dir, project / "node_modules/verimath-node")
        sample = shutil.copyfile(ROOT / "examples/node-gsm8k.mjs", project / "node-gsm8k.mjs")
        benchmark(args, sample)


def benchmark(args, sample):
    rows = load_data(args.dataset)
    inputs = [{"id": f"{i // len(MODELS) + 1}/{MODELS[i % len(MODELS)]}",
               "expected": key, "actual": text} for i, (key, text, _, _) in enumerate(rows)]
    payload = "".join(json.dumps(row) + "\n" for row in inputs).encode()
    commands = {
        "node": ["node", str(sample)],
        "native": [str(args.native.resolve()), "batch", "--gsm8k"],
    }
    times = {name: [] for name in commands}
    reference = None
    for trial in range(args.trials + 1):
        for name in (["native", "node"] if trial % 2 == 0 else ["node", "native"]):
            start = perf_counter()
            run = subprocess.run(commands[name], input=payload, capture_output=True, check=True)
            elapsed = perf_counter() - start
            results = [json.loads(line) for line in run.stdout.splitlines()]
            assert len(results) == len(rows)
            for i, row in enumerate(results):
                assert (row["line"], row["id"]) == (i + 1, inputs[i]["id"])
                result = row["result"]
                decision = {"equivalent": True, "not_equivalent": False}.get(result["status"])
                if name == "node":
                    assert result.pop("equivalent") is decision
                if decision is not None:
                    assert decision is rows[i][2], row["id"]
            if reference is None:
                reference = results
            assert results == reference, f"{name} changed a verdict or diagnostic"
            if trial:
                times[name].append(elapsed)
    report = {
        "dataset_revision": REV, "source_sha256": FILES, "rows": len(rows),
        "input_sha256": sha256(payload).hexdigest(),
        "normalized_output_sha256": sha256(json.dumps(reference, sort_keys=True).encode()).hexdigest(),
        "statuses": dict(Counter(row["result"]["status"] for row in reference)),
        "system": platform.platform(), "processor": platform.processor(),
        "node": subprocess.check_output(["node", "--version"], text=True).strip(),
        "native": subprocess.check_output([commands["native"][0], "--version"], text=True).strip(),
        "wasm_bytes": (args.module_dir / "verimath_bg.wasm").stat().st_size,
        "seconds": times, "median_seconds": {name: median(t) for name, t in times.items()},
    }
    output = json.dumps(report, indent=2) + "\n"
    print(output, end="")
    if args.output:
        args.output.write_text(output, encoding="utf-8")


if __name__ == "__main__":
    main()
