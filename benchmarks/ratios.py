"""Compare grading on the first response to each OpenR1 question with a ratio key."""
import argparse
from fractions import Fraction
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import sys

from grade_completions import measure
from absolute_tolerance import BOX, rational
from openr1 import DATASET, REVISION
from openr1_choices import SHARDS


def parts(text):
    values = [rational(token) for token in text.split(":")]
    if any(v is None or v < 0 for v in values):
        return None
    if len(values) == 1:
        values.append(Fraction(1))
    return values if any(values) else None


def submission(text):
    # Read the last boxed value only for independent labelling. The engines get
    # the full text. The reviewed endings include letters and unfinished work.
    _, marker, tail = text.rpartition(r"\boxed{")
    if not marker:
        return None
    match = BOX.fullmatch((marker + tail).strip().removesuffix(".").rstrip()
                          .removesuffix(r"\)").removesuffix(r"\]").removesuffix("$").rstrip())
    return parts(match[1]) if match else None


def agree(key, value):
    if value is None:
        return None
    # Independent oracle: compare every pair of components by cross multiplication.
    return len(key) == len(value) and all(a * d == b * c
        for a, b in zip(key, value) for c, d in zip(key, value))


def field(shards):
    import pyarrow.parquet as pq
    seen = set()
    for shard, (path, digest) in enumerate(zip(shards, SHARDS, strict=True)):
        with path.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
                raise ValueError(f"Unexpected contents for shard {shard}")
        with pq.ParquetFile(path) as table:
            index = -1
            for batch in table.iter_batches(columns=["uuid", "problem", "answer", "generations"], batch_size=64):
                for row in batch.to_pylist():
                    index += 1
                    key = row["answer"].strip()
                    question = " ".join(row["problem"].split())
                    if (question in seen or not re.fullmatch(r"[0-9]+(?:\s*:\s*[0-9]+)+", key)
                            or not re.search(r"\b(?:ratio|proportion|odds)\b", question, re.I)
                            or not row["generations"]):
                        continue
                    seen.add(question)
                    actual = row["generations"][0]
                    value = submission(actual)
                    yield {"id": [shard, index, row["uuid"]], "expected": row["answer"], "actual": actual,
                           "submitted_parts": None if value is None else list(map(str, value)),
                           "label": agree(parts(key), value)}


def controls(rows):
    for row in rows:
        key = parts(row["expected"])
        scaled = [q * 3 for q in key]
        changed = [*scaled[:-1], scaled[-1] + 1]
        for values in (scaled, changed):
            yield {"expected": row["expected"], "actual": r"Final answer: \boxed{" +
                   ":".join(map(str, values)) + "}", "label": agree(key, values)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=2, type=Path)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = list(field(args.shards))
    groups = {"field": rows, "controls": list(controls(rows))}
    raw = json.dumps(groups, ensure_ascii=False).encode()
    result = {"dataset": DATASET, "revision": REVISION, "shards_sha256": SHARDS,
              "python": platform.python_version(), "platform": platform.platform(),
              "input_sha256": hashlib.sha256(raw).hexdigest(),
              "rows": [{k: v for k, v in r.items() if k != "actual"} for r in rows], "engines": {}}
    for name in ("rc24_auto", "rc25_auto", "ratio", "math-verify"):
        exe = args.baseline_python if name == "rc24_auto" else sys.executable
        proc = subprocess.run([str(exe), __file__, "--measure", name], input=raw,
                              capture_output=True, timeout=300)
        if proc.returncode:
            raise RuntimeError(proc.stderr.decode(errors="replace")[-1600:])
        measured = json.loads(proc.stdout)
        expected = {"rc24_auto":"0.1.0rc24", "math-verify":"0.9.0"}.get(name, "0.1.0rc25")
        assert measured["version"] == expected, measured["version"]
        result["engines"][name] = measured
        print(name, measured["field"]["counts"], f"{measured['median_ms']:.3f} ms", flush=True)
    engines = result["engines"]
    for name in groups:
        assert engines["rc24_auto"][name] == engines["rc25_auto"][name]
        tallies = engines["ratio"][name]["counts"]
        assert not any(tallies.get(k) for k in ("incorrect_credit", "incorrect_penalty", "unlabelled_decision"))
    assert engines["ratio"]["controls"]["counts"] == {"accepted_match":len(rows), "rejected_difference":len(rows)}
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--measure"]:
        print(json.dumps(measure(sys.argv[2], json.load(sys.stdin.buffer), "ratio")))
    else:
        main()
