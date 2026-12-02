"""Audit byte locations and time dataset grading and single-row inspection."""
import json
import sys


def python_line(path, number):
    """A short Python inspector for the known-valid benchmark input."""
    from itertools import islice
    from verimath import Verifier
    with open(path, "rb") as src:
        row = json.loads(next(islice(src, number-1, number)))
    v = Verifier(completion=True, choices=row.get("choices"))
    result = v.verify(row["expected"], row["actual"])
    text = f'JSONL line {number} (id "{row["id"]}")\n' + result.explain(row["expected"], row["actual"])
    sys.stdout.buffer.write((text+"\n").encode())
    return 2 if result.equivalent is None else int(not result.equivalent)


def check_new_position(result, text):
    """Check the construct the offset points to in the original operand."""
    offset = result["offset"]
    data = text.encode()
    before, after = data[:offset].decode(), data[offset:].decode()
    assert offset <= len(data)
    box = r"\boxed{"
    reason = result["message"]
    if reason in {"multiple boxed answers in the final text", "expected a single final choice on its own answer line",
                  "box is an operand of a larger expression", "boxed value is introduced as a qualified or rejected answer"}:
        assert after.startswith(box) and box not in after[len(box):]
    elif reason == "unexpected text following the final box":
        # Locate the end of the last box independently of the reported offset.
        pos = text.rindex(box) + len(box)
        depth = 1
        while depth:
            depth += int(text[pos] == "{") - int(text[pos] == "}")
            pos += 1
        assert text[pos:].lstrip() == after and after
    elif reason == "reasoning block has no final answer":
        assert not before.strip() and after.startswith("<think>") and "</think>" not in after
    elif reason == "coefficient bit limit exceeded":
        assert after.startswith("^")
    elif reason == "irrational relation operands are outside the solver":
        assert after.startswith(">") and r"\sqrt" in before
    elif reason == "a rational polynomial is required here":
        assert after.startswith((r"\frac", r"\sqrt")) and before.rstrip().endswith(("(", "[", ","))
    else:
        raise AssertionError(f"unreviewed location class {reason}")


def main():
    import argparse
    from collections import Counter
    import hashlib
    import math
    from pathlib import Path
    import platform
    import statistics
    import subprocess
    import tempfile
    from time import perf_counter_ns
    from jsonl import make_workload
    from openr1 import DATASET, REVISION
    from openr1_choices import SHARDS
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--candidate-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    base = str(args.baseline_python.absolute())
    candidate = str(args.candidate_python.absolute())
    def wheel_version(interpreter):
        return subprocess.check_output([interpreter, "-Ic", "from importlib.metadata import version;print(version('verimath'))"], text=True).strip()
    base_version, candidate_version = map(wheel_version, (base, candidate))
    assert (base_version, candidate_version) == ("0.1.0rc13","0.1.0rc14")
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/"both.jsonl"
        with path.open("wb") as stream:
            for i, src in enumerate(args.shards):
                part = Path(tmp)/f"{i}.jsonl"
                make_workload(src, part, 1024, i)
                stream.write(part.read_bytes())
        raw = path.read_bytes()
        inputs = [json.loads(line) for line in raw.splitlines()]
        flags = ["-Im", "verimath", "batch", "--completion", str(path)]
        commands = {"batch_rc13": [base, *flags], "batch_rc14": [candidate, *flags]}
        lines = (1, 1024, 2031)
        for n in lines:
            commands[f"explain_{n}"] = [candidate, "-Im", "verimath", "explain", "--completion", "--line", str(n), str(path)]
            commands[f"python_{n}"] = [candidate, "-I", __file__, "--python-line", str(path), str(n)]
        observations, durations = {}, {name:[] for name in commands}
        names = list(commands)
        for i in range(22):
            shift = i % len(names)
            for name in names[shift:] + names[:shift]:
                start = perf_counter_ns()
                proc = subprocess.run(commands[name], capture_output=True, timeout=90)
                delta = perf_counter_ns() - start
                if proc.returncode not in (0,1,2):
                    raise RuntimeError(proc.stderr.decode(errors="replace")[-1000:])
                output = (proc.returncode, proc.stdout, proc.stderr)
                if i == 0:
                    observations[name] = output
                else:
                    assert output == observations[name], name
                    durations[name].append(delta)
        for n in lines:
            a, b = (observations[f"{s}_{n}"] for s in ("explain","python"))
            assert a[0] == b[0] and a[1].splitlines() == b[1].splitlines() and not a[2] and not b[2]
        old, new = (list(map(json.loads, observations[k][1].splitlines())) for k in ("batch_rc13","batch_rc14"))
        assert observations["batch_rc13"][2] == observations["batch_rc14"][2]
        counts, additions, missing = Counter(), Counter(), Counter()
        for i, (a,b,row) in enumerate(zip(old,new,inputs,strict=True), 1):
            assert a["id"] == b["id"] == row["id"] and a["line"] == b["line"] == i
            prior, current = a["result"], b["result"]
            assert prior == dict(current, offset=prior["offset"])
            if current["status"] in ("equivalent","not_equivalent"):
                counts["decided"] += 1
                assert current == prior
                continue
            counts["ungraded"] += 1
            if prior["offset"] is not None:
                assert current["offset"] == prior["offset"]
                counts["previously_located"] += 1
            elif current["offset"] is not None:
                check_new_position(current, row[current["side"]])
                additions[current["message"]] += 1
            else:
                missing[current["message"]] += 1
        timing = {k:dict(median_ms=statistics.median(v)/1e6,p95_ms=sorted(v)[math.ceil(.95*len(v))-1]/1e6,
                         samples_ns=v) for k,v in durations.items()}
        report = dict(dataset=DATASET,revision=REVISION,shard_sha256=SHARDS,input_bytes=len(raw),
                      input_sha256=hashlib.sha256(raw).hexdigest(),baseline=base_version,candidate=candidate_version,
                      python=platform.python_version(),platform=platform.platform(),rows=len(inputs),counts=counts,
                      additions=additions,missing=missing,timing=timing,
                      inspected=[dict(line=n,id=inputs[n-1]["id"],status=new[n-1]["result"]["status"]) for n in lines])
        args.output.write_text(json.dumps(report,indent=2)+"\n",encoding="utf8")
        print(f"{len(inputs)} rows: {counts['decided']} decisions, {counts['ungraded']} ungraded")
        print(f"Located {counts['previously_located']} -> {counts['previously_located']+sum(additions.values())}; {sum(additions.values())} new locations checked")
        for name, value in timing.items():
            print(f"{name:13} median {value['median_ms']:.2f} ms  p95 {value['p95_ms']:.2f} ms")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--python-line"]:
        raise SystemExit(python_line(sys.argv[2], int(sys.argv[3])))
    main()
