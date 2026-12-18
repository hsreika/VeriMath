"""Interleave public and candidate engines on identical scalar, domain and full-response inputs."""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from time import perf_counter_ns

from measurements import nearest_rank

HERE = Path(__file__).resolve().parent


def expanded():
    return [("60°", "30°", None), ("ln(6)", "ln(2)+ln(3)", None),
            (r"\{1,2\}", r"\{2,1\}", None), ("y=x-1", "y=x+1", None)] * 75


def inputs(directory):
    from itertools import islice
    from openr1_full import source
    from verimath.openr1 import _choices
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    shard = manifest["shards"][0]
    path = directory / Path(shard["path"]).name
    with path.open("rb") as stream:
        assert file_digest(stream, "sha256").hexdigest() == shard["sha256"]
    full = []
    for row in islice(source(path, ["problem","answer","question_type","generations"]), 0, 2048, 8):
        labels = _choices(row["problem"], row["answer"]) if row["question_type"] == "MCQ" else None
        full.extend((row["answer"], text, labels) for text in row["generations"])
    return {"scalar": [("1/2","0.5",None), ("(x+1)^2","x^2+2*x+1",None), ("3/4","2/3",None)] * 100,
            "expanded": expanded(),
            "completions": full}


def worker(profile, cpu):
    import psutil
    from verimath import Verifier, _native
    if cpu is not None:
        psutil.Process().cpu_affinity([cpu])
    workloads = json.load(sys.stdin)
    output = {}
    repeats = 30 if profile else 3
    for name, rows in workloads.items():
        options = {"cache_size": 0} if name.endswith("_uncached") else {}
        verifiers = {c: Verifier(choices=c, completion=name == "completions", workers=1, **options) for _, _, c in rows}
        times, outcomes = [], Counter()
        for i in range(repeats + 1):
            for key, actual, labels in rows:
                verifier = verifiers[labels]
                start = perf_counter_ns()
                status = verifier.verify(key, actual).status
                elapsed = perf_counter_ns() - start
                if i:
                    times.append(elapsed)
                    outcomes[status] += 1
        times.sort()
        output[name] = dict(pairs=len(rows), repetitions=repeats, median_us=median(times)/1000,
                            p95_us=nearest_rank(times, 95)/1000, p99_us=nearest_rank(times, 99)/1000,
                            calls_per_second=1e9*len(times)/sum(times), outcomes=outcomes)
    with open(_native.__file__, "rb") as f:
        binary = file_digest(f, "sha256").hexdigest()
    info = psutil.Process().memory_info()
    print(json.dumps(dict(version=version("verimath"), native_sha256=binary, python=platform.python_version(),
                          workloads=output, end_rss_mib=info.rss/2**20,
                          peak_working_set_mib=getattr(info, "peak_wset", 0)/2**20 or None)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("public_python", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--profile-expanded", action="store_true",
                        help="repeat the mixed workload and its four components with and without reference caching")
    parser.add_argument("--cpu", type=int, help="bind each timing worker to one logical CPU where supported")
    args = parser.parse_args()
    order = (args.public_python, sys.executable, sys.executable, args.public_python)
    if args.profile_expanded:
        mixed = expanded()
        components = dict(zip(("angle", "log", "set", "line"), mixed[:4], strict=True))
        workloads = {"expanded": mixed, **{k: [v] * len(mixed) for k, v in components.items()}}
        workloads.update({f"{k}_uncached": v for k, v in workloads.items()})
        order += (sys.executable, args.public_python, args.public_python, sys.executable)
    else:
        workloads = inputs(args.directory)
    data = json.dumps(workloads).encode()
    result = dict(platform=platform.platform(), cpu=platform.processor(), corpus_sha256=sha256(data).hexdigest(), runs=[])
    if args.cpu is not None:
        result["affinity"] = args.cpu
    for interpreter in order * 2:
        command = [interpreter, __file__, "--worker", str(int(args.profile_expanded))]
        if args.cpu is not None:
            command.append(str(args.cpu))
        result["runs"].append(json.loads(subprocess.check_output(command, input=data)))
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--worker"]:
        worker(len(sys.argv) > 2 and sys.argv[2] == "1", int(sys.argv[3]) if len(sys.argv) > 3 else None)
    else:
        main()
