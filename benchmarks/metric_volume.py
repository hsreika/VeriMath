"""Compare tagged RC57 and an installed candidate on reviewed OpenR1 volume questions."""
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
from tempfile import TemporaryDirectory
from time import perf_counter_ns

# References are the independently calculated volumes in litres or millilitres.
# See metric-volume.md for the calculation for each source question.
QUESTIONS = {
    0: {2317: ("L", "240000"), 7123: ("mL", "20"), 8558: ("mL", "12288*pi")},
    1: {1695: ("mL", "60"), 4363: ("L", "7200"), 10353: ("mL", "90")},
    19: {6262: ("mL", "pi/9")},
}


def select(paths, pins):
    import pyarrow.parquet as pq

    rows = []
    for (shard, wanted), path in zip(QUESTIONS.items(), paths, strict=True):
        with path.open("rb") as source:
            assert file_digest(source, "sha256").hexdigest() == pins[shard]
        table = pq.read_table(path, columns=["uuid", "generations"])
        for index, (unit, reference) in wanted.items():
            item = table.slice(index, 1).to_pylist()[0]
            for generation, text in enumerate(item["generations"]):
                rows.append(dict(shard=shard, row=index, uuid=item["uuid"], generation=generation,
                                 unit=unit, reference=reference, text=text))
    return rows


def measure(rows):
    from verimath import Verifier, _native

    graders = {unit: Verifier(unit=unit, completion=True, require_unit=True, workers=1)
               for unit in {row["unit"] for row in rows}}
    jobs = [(graders[r["unit"]], r["reference"], r["text"]) for r in rows]

    def grade():
        return [grader.verify(key, text).status for grader, key, text in jobs]

    observed = grade()
    times = []
    for _ in range(11):
        start = perf_counter_ns()
        for _ in range(20):
            statuses = grade()
        times.append((perf_counter_ns() - start) / 20e6)
        assert statuses == observed
    nearby = [grader.verify(f"({key}) + 1", text).equivalent for grader, key, text in jobs]
    return dict(version=version("verimath"), native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                statuses=observed, nearby=nearby, sweep_ms=times, median_ms=median(times))


def replay(paths):
    from openr1_import import digest, grade

    root = Path(__file__).resolve().parent
    sources = json.loads((root / "openr1-generations-results.json").read_bytes())["shards"]
    previous = json.loads((root / "slanted-relations-results.json").read_bytes())["shards"]
    report = {}
    with TemporaryDirectory() as directory:
        output = Path(directory) / "verdicts.jsonl"
        for shard, source in zip(QUESTIONS, paths, strict=True):
            pin = sources[str(shard)]
            assert digest(source) == pin["export_sha256"]
            summary = grade([sys.executable, "-Im", "verimath", "batch"], source, output)
            actual = digest(output)
            assert summary["rows"] == pin["responses"] and actual == previous[str(shard)]["verdict_sha256"]
            report[shard] = dict(rows=summary["rows"], input_sha256=pin["export_sha256"], verdict_sha256=actual)
    return report


def main():
    from metric_area import PINS

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=3, help="OpenR1 all/train shards 0, 1 and 19")
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--exports", type=Path, nargs=3, help="also replay the three all-generation JSONL exports")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = select(args.shards, PINS)
    payload = json.dumps(rows).encode()
    results = {}
    for name, exe in (("public", args.baseline_python), ("candidate", sys.executable)):
        results[name] = json.loads(subprocess.check_output([exe, "-I", __file__, "--worker"], input=payload))
    public, candidate = results["public"], results["candidate"]
    assert public["version"] == "0.1.0rc57"
    cases = []
    for i, row in enumerate(rows):
        # Both pool responses return the option letter D, with no numerical label.
        option = (row["shard"], row["row"]) == (1, 4363)
        assert public["statuses"][i] not in ("equivalent", "not_equivalent")
        if option:
            assert candidate["statuses"][i] == "unsupported_expression" and candidate["nearby"][i] is None
        else:
            assert candidate["statuses"][i] == "equivalent" and candidate["nearby"][i] is False, row["uuid"]
        cases.append({k: v for k, v in row.items() if k != "text"})
    report = dict(revision="e4e141ec9dea9f8326f4d347be56105859b2bd68", shard_sha256=PINS,
                  python=platform.python_version(), platform=platform.platform(), processor=platform.processor(),
                  pyarrow=version("pyarrow"), cases=cases, engines=results)
    if args.exports:
        report["default_replay"] = replay(args.exports)
    args.output.write_bytes((json.dumps(report, indent=2) + "\n").encode())
    for name, result in results.items():
        print(name, dict(Counter(result["statuses"])), f'{result["median_ms"]:.3f} ms per {len(rows)} responses')


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        print(json.dumps(measure(json.load(sys.stdin))))
    else:
        main()
