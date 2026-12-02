"""Measure ordered, fully scored TRL rollouts through the installed Python API."""
import argparse
import hashlib
from importlib.metadata import version
from importlib.util import module_from_spec, spec_from_file_location
import json
import math
from pathlib import Path
import platform
from statistics import median
import sys
from time import perf_counter_ns


def measure(make_reward, prefix, count):
    contents = [prefix + r" Final: \(\boxed{" + value + r"}\)." for value in ("1", "2", "x/x")]
    prompts = ["1"] * count
    completions = [contents[i % 3] for i in range(count)]
    expected = [[1., 0., None][i % 3] for i in range(count)]
    reward = make_reward()
    report = dict(pairs=count, utf8_bytes=sum(len(s.encode()) + 1 for s in completions),
                  sha256=hashlib.sha256(json.dumps([prompts, completions]).encode()).hexdigest())
    try:
        first = reward(completions, prompts)
    except RuntimeError as error:
        return dict(report, error=str(error))
    if first != expected:
        raise ValueError("warm-up scores differ from the expected reward sequence")
    times = []
    for _ in range(21):
        start = perf_counter_ns()
        scores = reward(completions, prompts)
        times.append(perf_counter_ns() - start)
        if scores != expected:
            raise ValueError("timed scores differ from the expected reward sequence")
    return dict(report, samples_ns=times, median_ms=median(times)/1e6,
                p95_ms=sorted(times)[math.ceil(.95*len(times))-1]/1e6)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--example", type=Path, help="path to a previous release's examples/trl_reward.py")
    args = parser.parse_args()
    if args.example:
        spec = spec_from_file_location("trl_example", args.example)
        module = module_from_spec(spec)
        spec.loader.exec_module(module)
        make_reward = module.make_reward
    else:
        from verimath.trl import make_reward
    scenarios = [("short", "Work.", 512), ("long_ascii", "Think. " * 4500, 280),
                 ("long_unicode", "Étape. " * 4500, 280)]
    results = {name: measure(make_reward, prefix, n) for name, prefix, n in scenarios}
    report = dict(verimath=version("verimath"), python=sys.version, platform=platform.platform(),
                  adapter="repository example" if args.example else "installed verimath.trl", results=results)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print({key: data.get("median_ms", data.get("error")) for key, data in results.items()})


if __name__ == "__main__":
    main()
