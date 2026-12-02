"""Audit rational final answers and compare two ways to grade an absolute error."""
import argparse
from collections import Counter
from decimal import Decimal, localcontext
from fractions import Fraction
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
from time import perf_counter_ns

# The independent reader recognizes only short, complete numeric literals.
DIGITS = r"[0-9]{1,12}"
NUMBER = rf"[+-]?(?:{DIGITS}(?:\.{DIGITS})?|\.{DIGITS})"
FRACTION = re.compile(rf"([+-]?)\\[dt]?frac\s*\{{\s*([+-]?{DIGITS})\s*\}}\s*\{{\s*([+-]?{DIGITS})\s*\}}")
BOX = re.compile(r"\\boxed\{([^{}]*(?:\{[^{}]*\}[^{}]*){0,2})\}")
WRAPPERS = (("$$", "$$"), ("$", "$"), (r"\[", r"\]"), (r"\(", r"\)"), ("", ""))
LEAD = re.compile(r"(?:(?:thus|so|hence|therefore),\s*)?(?:the (?:final |correct )?answer is|final answer:|answer:|final:)", re.I)


def rational(text):
    text = text.strip().replace("−", "-")
    for left, right in WRAPPERS[:-1]:
        if text.startswith(left) and text.endswith(right):
            text = text[len(left):-len(right)].strip()
            break
    if re.fullmatch(NUMBER, text):
        return Fraction(text)
    fraction = FRACTION.fullmatch(text)
    if fraction:
        sign, n, d = fraction.groups()
        if int(d):
            return Fraction(int(n) * (-1 if sign == "-" else 1), int(d))
    slash = re.fullmatch(rf"([+-]?{DIGITS})\s*/\s*([+-]?{DIGITS})", text)
    if slash and int(slash[2]):
        return Fraction(int(slash[1]), int(slash[2]))
    return None


def terminal_box(completion):
    text = completion.strip()
    if text.startswith("<think>"):
        thinking, close, text = text[7:].partition("</think>")
        if not close or "<think>" in thinking:
            return None
    if "<think>" in text or "</think>" in text or text.count(r"\boxed{") != 1:
        return None
    prefix, _, tail = text.rpartition(r"\boxed{")
    if len(tail) > 150:
        return None
    match = BOX.match(r"\boxed{" + tail)
    if not match:
        return None
    suffix = (r"\boxed{" + tail)[match.end():].strip().removesuffix(".").strip()
    for opening, closing in WRAPPERS:
        if suffix != closing or not prefix.rstrip().endswith(opening):
            continue
        if not opening and prefix.rstrip().endswith(("$", r"\[", r"\(")):
            continue
        before = prefix.rstrip().removesuffix(opening) if opening else prefix
        if opening in ("$", "$$") and before.endswith("$"):
            continue
        last = before.rsplit("\n", 1)[-1].strip()
        if not last or LEAD.fullmatch(last):
            return match[1]
    return None


def submission(completion):
    box = terminal_box(completion)
    return rational(box) if box is not None else None


def selected(shards):
    import pyarrow.parquet as pq
    from openr1_choices import SHARDS
    seen, rows = set(), []
    for i, (path, expected_hash) in enumerate(zip(shards, SHARDS, strict=True)):
        with path.open("rb") as source:
            if hashlib.file_digest(source, "sha256").hexdigest() != expected_hash:
                raise ValueError(f"unexpected contents of shard {i}")
        index = -1
        with pq.ParquetFile(path) as table:
            for batch in table.iter_batches(columns=["uuid","problem","answer","generations"], batch_size=64):
                for row in batch.to_pylist():
                    index += 1
                    problem = " ".join(row["problem"].split())
                    key = rational(row["answer"])
                    if key is None or problem in seen:
                        continue
                    for gen, text in enumerate(row["generations"]):
                        value = submission(text)
                        if value is None or (key.denominator == value.denominator == 1):
                            continue
                        seen.add(problem)
                        rows.append(dict(shard=i, index=index, generation=gen, id=row["uuid"], problem=row["problem"],
                                         expected=row["answer"], actual=text, key=str(key), value=str(value)))
                        break
    return rows


def classify(truth, score):
    if score is None:
        return "ungraded_match" if truth else "ungraded_difference"
    if truth == score:
        return "accepted_match" if score else "rejected_difference"
    return "incorrect_credit" if score else "incorrect_penalty"


def check_reviewed_questions(differences):
    """Recompute selected original questions independently of the dataset keys."""
    from itertools import combinations
    from math import comb
    f = Fraction
    edges = list(combinations(range(4), 2))
    connected = 0
    for mask in range(1 << len(edges)):
        reached = {0}
        for _ in range(3):
            for i, (a, b) in enumerate(edges):
                if mask & (1 << i) and (a in reached or b in reached):
                    reached.update((a, b))
        connected += 1 in reached
    pairs = list(combinations(range(1, 7), 2))
    win = f(sum(a*b % 4 == 0 for a, b in pairs), len(pairs))
    arithmetic = ((f("3.4")-f("1.275"))*f(16,17)/(f(5,18)*(1+f(7,85)+6+f(2,17)))
                  + f(1,2)*(2+f("12.5")/(f("5.75")+f(1,2))))
    checks = {
        "fcf3ddd8": (f(connected, 64), "key", "enumerate the 64 equally likely four-vertex graphs"),
        "d69b0ebd": (4*win**3*(1-win), "key", "enumerate two distinct balls, then count exactly three wins in four draws"),
        "ef89af98": (f(2, f(1,7)+f(1,13)), "key", "assuming the meteors overtake the ship, average the two relative rates and invert for the period of one stream"),
        "16055a8b": (arithmetic, "key", "evaluate the printed expression including both mixed numbers"),
        "b93e4dd0": (8-(f("7.14")/3-(2+f(2,9))/f("2.5"))+f(".1"), "value", "evaluate the mixed-number expression"),
        "4631ace0": (f(100,comb(45,6)), "value", "divide 100 distinct tickets by the number of six-number combinations"),
    }
    verified = []
    for prefix, (gold, side, method) in checks.items():
        [row] = [r for r in differences if r["id"].startswith(prefix+"-")]
        assert Fraction(row[side]) == gold
        verified.append(dict(id=row["id"], reference=row["key"], submission=row["value"],
                             computed=str(gold), agrees_with=side, method=method))
    return verified


def measure(worker, cases):
    from verimath import Verifier
    if worker == "rc14_predicate":
        verifier = Verifier()
        truth = verifier.prepare("0=0")
        def check(r, v, tol):
            return truth.verify(f"abs(({v})-({r}))<={tol}").equivalent
    elif worker == "python_fraction":
        limits = {(r,tol): (Fraction(r)-Fraction(tol), Fraction(r)+Fraction(tol)) for r, _, tol in cases}
        def check(r, v, tol):
            low, high = limits[r,tol]
            return low <= Fraction(v) <= high
    else:
        graders = {tol: Verifier(abs_tol=tol) for _, _, tol in cases}
        def check(r, v, tol):
            return graders[tol].verify(r, v).equivalent

    expected = [abs(Fraction(r)-Fraction(v)) <= Fraction(tol) for r, v, tol in cases]
    times = []
    for run in range(22):
        start = perf_counter_ns()
        results = [check(*row) for row in cases]
        elapsed = perf_counter_ns()-start
        if results != expected:
            raise AssertionError(f"{worker} disagrees with the rational oracle")
        if run:
            times.append(elapsed)
    return dict(version=platform.python_version() if worker == "python_fraction" else version("verimath"), samples_ns=times,
                median_ms=statistics.median(times)/1e6, p95_ms=sorted(times)[19]/1e6)


def main():
    from verimath import Verifier
    from openr1 import DATASET, REVISION
    from openr1_choices import SHARDS
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", type=Path, nargs=2)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = selected(args.shards)
    exact = Verifier(completion=True)
    numeric = Verifier(completion=True, abs_tol="0.01")
    counts = {"exact": Counter(), "fixed_0.01": Counter()}
    differences = []
    digests = hashlib.sha256()
    integral = None
    for row in rows:
        key, value = Fraction(row["key"]), Fraction(row["value"])
        fields = [row["shard"],row["index"],row["generation"],row["id"],row["expected"],row["actual"]]
        encoded = json.dumps(fields, ensure_ascii=False, separators=(",",":")).encode()
        digests.update(encoded + b"\n")
        item = {k: row[k] for k in ("shard","index","generation","id","key","value")}
        outcomes = {}
        for name, grader, label in (("exact",exact,key==value), ("fixed_0.01",numeric,abs(key-value)<=Fraction(1,100))):
            verdict = grader.verify(row["expected"], row["actual"])
            outcomes[name] = verdict.status
            counts[name][classify(label, verdict.equivalent)] += 1
        if key != value:
            differences.append(dict(item, sha256=hashlib.sha256(encoded).hexdigest(), **outcomes))
        if row["id"].startswith("7abe1771-") and key==Fraction("0.6956") and value==Fraction("0.70"):
            with localcontext() as ctx:
                ctx.prec=50
                integral=str(Decimal(2).ln())
            assert abs(Decimal(integral)-Decimal("0.70")) < Decimal("0.01")
            assert outcomes == {"exact":"not_equivalent", "fixed_0.01":"equivalent"}
    assert integral and differences
    if any(c["incorrect_credit"] or c["incorrect_penalty"] for c in counts.values()):
        raise AssertionError(counts)

    # Build exact rational controls from 64 distinct keys. Every key appears
    # at both inclusive endpoints and one millionth outside each endpoint.
    keys = list(dict.fromkeys(r["key"] for r in rows))[:64]
    cases = []
    for i, r in enumerate(keys):
        tol = ("0.01", "0.0001")[i % 2]
        for sign in (-1,1):
            for extra in (0, Fraction(1,10**6)):
                v = Fraction(r) + sign*(Fraction(tol)+extra)
                cases.append((r,str(v),tol))
    raw = json.dumps(cases).encode()
    timings = {}
    for worker, interpreter in (("rc14_predicate",args.baseline_python.absolute()),("rc15_abs_tol",sys.executable),("python_fraction",sys.executable)):
        proc = subprocess.run([str(interpreter),__file__,"--worker",worker],input=raw,capture_output=True,check=True)
        timings[worker] = json.loads(proc.stdout)
    assert (timings["rc14_predicate"]["version"],timings["rc15_abs_tol"]["version"]) == ("0.1.0rc14","0.1.0rc15")
    report = dict(dataset=DATASET, revision=REVISION, shard_sha256=SHARDS, rows=len(rows),
                  input_sha256=digests.hexdigest(), natural_key_differences=len(differences),
                  counts=counts, differences=differences, reviewed=check_reviewed_questions(differences), integral=integral,
                  controlled_pairs=len(cases), control_sha256=hashlib.sha256(raw).hexdigest(),
                  python=platform.python_version(), platform=platform.platform(), timings=timings)
    args.output.write_text(json.dumps(report,indent=2)+"\n",encoding="utf8")
    print(f"{len(rows)} distinct questions, {len(differences)} naturally different final values")
    for mode, result in counts.items():
        print(mode, dict(result))
    for worker, result in timings.items():
        print(f"{worker} / {len(cases)} controls: median {result['median_ms']:.3f} ms, p95 {result['p95_ms']:.3f} ms")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--worker"]:
        print(json.dumps(measure(sys.argv[2], json.load(sys.stdin.buffer))))
    else:
        main()
