"""Compare compact polynomial grading on the first eligible answer per question in two OpenR1 shards."""
import argparse
from collections import Counter, defaultdict
from fractions import Fraction
from functools import lru_cache
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import combinations_with_replacement
import json
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from time import perf_counter_ns

from absolute_tolerance import terminal_box
from openr1_choices import SHARDS


@lru_cache(maxsize=26)
def term_pattern(variable):
    num = r"(?:[0-9]{1,9}(?:\.[0-9]{1,9})?|\.[0-9]{1,9})"
    return re.compile(rf"\s*([+-]?)\s*(?:(?:({num})\s*(\*)?\s*)?{variable}"
                      rf"(?:\s*\^\s*(?:\{{([0-9]{{1,2}})\}}|([0-9]{{1,2}})))?|({num}))\s*")


def coefficients(text, variable):
    """Read a flat sum of monomials and collect exact coefficients by degree."""
    if not text.strip() or len(text) > 150:
        return None
    parts = defaultdict(Fraction)
    pos = 0
    compact = False
    while pos < len(text):
        match = term_pattern(variable).match(text, pos)
        if match is None or (pos and not match[1]):
            return None
        sign, coefficient, times, braced, plain, constant = match.groups()
        power = 0 if constant else int(braced or plain or 1)
        if power > 32:
            return None
        compact |= coefficient is not None and times is None
        parts[power] += (-1 if sign == "-" else 1) * Fraction(constant or coefficient or 1)
        pos = match.end()
    return {d: c for d, c in parts.items() if c}, compact


def field(shards):
    import pyarrow.parquet as pq

    seen = set()
    for shard, (path, digest) in enumerate(zip(shards, SHARDS, strict=True)):
        with path.open("rb") as stream:
            if file_digest(stream, "sha256").hexdigest() != digest:
                raise ValueError(f"Unexpected shard {shard}")
        with pq.ParquetFile(path) as parquet:
            index = -1
            for batch in parquet.iter_batches(columns=["uuid", "problem", "answer", "generations"], batch_size=64):
                for row in batch.to_pylist():
                    index += 1
                    key = row["answer"].strip()
                    names = set(re.findall(r"[a-zA-Z]", key))
                    if len(names) != 1 or not row["generations"]:
                        continue
                    variable, = names
                    if variable in {"e", "i", "j"} or not variable.islower():
                        continue
                    target = coefficients(key, variable)
                    if target is None:
                        continue
                    question = " ".join(row["problem"].split())
                    if question in seen:
                        continue
                    for gen, actual in enumerate(row["generations"]):
                        box = terminal_box(actual)
                        candidate = coefficients(box, variable) if box is not None else None
                        if candidate is None or not (target[1] or candidate[1]):
                            continue
                        seen.add(question)
                        yield {"row": f"{shard}/{index}", "generation": gen, "uuid": row["uuid"],
                               "variable": variable, "key": row["answer"], "boxed": box,
                               "match": target[0] == candidate[0],
                               "response_sha256": sha256(actual.encode()).hexdigest()}, actual
                        break


def measure(pairs):
    from verimath import Verifier

    graders = {v: Verifier(variable=v, completion=True, workers=1) for v in {p[0] for p in pairs}}
    samples = []
    for trial in range(16):
        start = perf_counter_ns()
        outcomes = [graders[v].verify(key, answer).status for v, key, answer in pairs]
        elapsed = (perf_counter_ns() - start) / 1e6
        if trial:
            assert outcomes == previous
            samples.append(elapsed)
        previous = outcomes
    return {"statuses": outcomes, "median_ms": median(samples), "elapsed_ms": samples}


def three_term_colourings(k):
    # A monochromatic triple is allowed to repeat a summand.
    patterns = []
    for values in combinations_with_replacement(range(1, k + 1), 3):
        total = sum(values)
        if total <= k:
            patterns.append(sum(1 << (i-1) for i in {*values, total}))
    return sum(all(bits & mask not in {0, mask} for mask in patterns) for bits in range(1 << k))


def run(shards, baseline, output):
    rows, pairs, explicit, controls = [], [], [], []
    for row, response in field(shards):
        rows.append(row)
        pairs.append((row["variable"], row["key"], response))
        # Insert operators only inside the already parsed key and terminal polynomial.
        v, box = row["variable"], row["boxed"]
        adjacent = re.compile(rf"(?<=[0-9])(\s*)({v})")
        pos = response.rindex(r"\boxed{" + box + "}") + len(r"\boxed{")
        written = adjacent.sub(r"*\1\2", box)
        explicit.append((v, adjacent.sub(r"*\1\2", row["key"]), response[:pos] + written + response[pos+len(box):]))
        controls.append((row["variable"], f"({row['boxed']})+1", response))
    if not rows:
        raise ValueError("No eligible rows")
    prior = subprocess.run([baseline, __file__, "--worker"], check=True, capture_output=True,
                           input=json.dumps([pairs, explicit]).encode(), timeout=180)
    runs = json.loads(prior.stdout)
    runs.update(current=measure(pairs), current_explicit=measure(explicit), controls=measure(controls))
    for name, result in runs.items():
        statuses = result["statuses"]
        for row, status in zip(rows, statuses, strict=True):
            correct = "equivalent" if row["match"] and name != "controls" else "not_equivalent"
            if (name != "baseline" or status in {"equivalent", "not_equivalent"}) and status != correct:
                raise AssertionError((row, name, status))
            row[name] = status
        result["statuses"] = dict(Counter(statuses))
        print(name, result["statuses"], f"{result['median_ms']:.3f} ms per {len(rows)} responses")
    report = {"python": platform.python_version(), "platform": platform.platform(),
              "version": version("verimath"), "shard_sha256": SHARDS, "rows": rows, **runs}
    disagreements = {row["row"]: row for row in rows if not row["match"]}
    assert set(disagreements) == {"0/5046", "0/10666"}
    avoided = {k: three_term_colourings(k) for k in (10, 11)}
    assert avoided[10] > 0 and avoided[11] == 0
    assert coefficients(disagreements["0/5046"]["boxed"], "n")[0] == {1: 4, 0: -3}
    reflected = disagreements["0/10666"]
    assert coefficients(reflected["boxed"], "x")[0] == {0: 2, 1: -1}
    assert coefficients(reflected["key"], "x")[0] == {0: -2, 1: 3}
    report["colourings_avoiding_monochromatic_triples"] = avoided
    output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1:] == ["--worker"]:
        original, explicit = json.load(sys.stdin)
        print(json.dumps({name: dict(version=version("verimath"), **measure(data))
                          for name, data in [("baseline", original), ("baseline_explicit", explicit)]}))
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("shards", type=Path, nargs=2)
        parser.add_argument("--baseline-python", type=Path, required=True)
        parser.add_argument("--output", type=Path, required=True)
        args = parser.parse_args()
        run(args.shards, args.baseline_python, args.output)
