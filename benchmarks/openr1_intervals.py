"""Compare installed wheels on independently recognizable OpenR1 interval pairs."""
import argparse
from collections import Counter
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


def endpoint(text):
    import sympy as sp
    value = text.strip().replace("−", "-")
    if re.fullmatch(r"[+-]?(?:\\infty|∞|inf)", value):
        return -sp.oo if value.startswith("-") else sp.oo
    if re.fullmatch(r"[+-]?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)", value):
        return sp.Rational(value)
    quotient = re.fullmatch(r"([+-]?[0-9]+)\s*/\s*([0-9]+)", value)
    if quotient and int(quotient[2]):
        return sp.Rational(int(quotient[1]), int(quotient[2]))
    fraction = re.fullmatch(r"([+-]?)\\(?:d|t)?frac\s*\{([+-]?[0-9]+)\}\s*\{([0-9]+)\}", value)
    if fraction and int(fraction[3]):
        return (-1 if fraction[1] == "-" else 1) * sp.Rational(int(fraction[2]), int(fraction[3]))
    return None


def interval_set(text):
    import sympy as sp
    if len(text) > 500:
        return None
    parts = re.split(r"\\cup(?![A-Za-z])|∪", text.strip())
    membership = re.match(r"\s*([a-z])\s*(?:\\in(?![A-Za-z])|∈)\s*", parts[0])
    variable = membership[1] if membership else None
    if membership:
        parts[0] = parts[0][membership.end():]
    ranges = []
    for part in parts:
        m = re.fullmatch(r"\s*(?P<sized>\\left\s*)?(?P<open>[\[(])(?P<lo>[^,;]+)[,;](?P<hi>[^,;]+?)"
                         r"(?(sized)\\right\s*)(?P<close>[\])])\s*", part)
        if not m:
            return None
        lc, uc = m["open"] == "[", m["close"] == "]"
        # Require unambiguous set notation even when the two sides look alike.
        if not membership and len(parts) == 1 and lc == uc:
            return None
        lo, hi = endpoint(m["lo"]), endpoint(m["hi"])
        if lo is None or hi is None or lo > hi or lo == sp.oo or hi == -sp.oo:
            return None
        if (lc and lo == -sp.oo) or (uc and hi == sp.oo):
            return None
        ranges.append(sp.Interval(lo, hi, left_open=not lc, right_open=not uc))
    return variable, sp.Union(*ranges)


def final_set(completion):
    text = completion.strip()
    if text.startswith("<think>"):
        _, end, text = text.partition("</think>")
        if not end:
            return None
    if text.count(r"\boxed{") != 1:
        return None
    head, tail = text.split(r"\boxed{")
    if len(tail) > 520:
        return None
    tail = tail.rstrip().removesuffix(".").rstrip()
    for left, right in [(r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")]:
        if tail.endswith(right):
            if not head.rstrip().endswith(left):
                return None
            head = head.rstrip()[:-len(left)]
            tail = tail[:-len(right)].rstrip()
            break
    # Only a final answer introduced by a line break, a colon, or “is”.
    if head.strip() and not re.search(r"(?:\n|:|\bis)\s*\Z", head, re.IGNORECASE):
        return None
    return interval_set(tail[:-1]) if tail.endswith("}") else None


def grade(pairs, reference_variables=False):
    from verimath import Verifier
    default = Verifier(completion=True)
    if reference_variables:
        # The problem's variable comes only from the reference. Never infer it
        # from a candidate or its label. An unnamed interval uses the default.
        graders = {"x": default}
        routes = []
        for expected, _ in pairs:
            member = re.match(r"\s*([a-z])\s*(?:\\in(?![A-Za-z])|∈|in\b)", expected)
            name = member[1] if member else "x"
            if name not in graders:
                graders[name] = Verifier(completion=True, variable=name)
            routes.append(graders[name])
    else:
        routes = [default] * len(pairs)

    def run():
        return [grader.verify(*pair).status for grader, pair in zip(routes, pairs, strict=True)]
    expected = run()
    durations = []
    for _ in range(21):
        start = perf_counter_ns()
        actual = run()
        durations.append(perf_counter_ns() - start)
        if actual != expected:
            raise RuntimeError("verdicts changed between repetitions")
    return dict(version=version("verimath"), python=platform.python_version(), statuses=expected,
                sweep_median_ms=statistics.median(durations)/1e6, samples_ns=durations)


def near_miss(actual):
    """Flip exact membership at one finite boundary, or at zero for a constant set."""
    import sympy as sp
    variable, original = actual
    point = min(original.boundary) if original.boundary else sp.Integer(0)
    difference = sp.FiniteSet(point)
    changed = original.symmetric_difference(difference)
    parts = changed.args if isinstance(changed, sp.Union) else [changed]
    literals = []
    for part in parts:
        if part == sp.S.EmptySet:
            literals.append("(0,0)")
        elif isinstance(part, sp.FiniteSet):
            literals.extend(f"[{q},{q}]" for q in part)
        else:
            lo = "-inf" if part.start == -sp.oo else str(part.start)
            hi = "inf" if part.end == sp.oo else str(part.end)
            literals.append(("(" if part.left_open else "[") + lo + "," + hi + (")" if part.right_open else "]"))
    text = (variable or "x") + r" \in " + " ∪ ".join(literals)
    if interval_set(text)[1].symmetric_difference(original) != difference:
        raise ValueError("generated reference differs on more than the recorded point")
    return text, str(point)


def main():
    from openr1_integers import DATASET, REVISION, SHARD_SHA256, shard_rows
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--shard-index", type=int, choices=(0, 1), default=0,
                        help="zero-based shard within the pinned all/train split")
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--reference-variables", action="store_true",
                        help="configure the candidate verifier with each reference's declared variable")
    args = parser.parse_args()
    with args.shard.open("rb") as f:
        sha = hashlib.sha256()
        for block in iter(lambda: f.read(1024*1024), b""):
            sha.update(block)
    digests = (SHARD_SHA256, "9c3aa4f99ccc3c3a9a3ca7e9da5d88335fc4a062e1f2972d9099b7cacf56b7ea")
    if sha.hexdigest() != digests[args.shard_index]:
        raise ValueError("the shard differs from the pinned dataset revision")
    pairs, controls, records = [], [], []
    scanned = 0
    for idx, row in enumerate(shard_rows(args.shard)):
        scanned += 1
        a = interval_set(row["answer"])
        if a is None:
            continue
        completion = row["generations"][0]
        b = final_set(completion)
        if b is None or a[0] and b[0] and a[0] != b[0]:
            continue
        pair = [row["answer"], completion]
        pairs.append(pair)
        control, witness = near_miss(b)
        controls.append([control, completion])
        records.append(dict(index=idx, uuid=row["uuid"], equivalent=a[1] == b[1],
                            expected_set=str(a[1]), actual_set=str(b[1]),
                            control_reference=control, distinguishing_point=witness,
                            sha256=hashlib.sha256(json.dumps(pair, ensure_ascii=False).encode()).hexdigest()))
    if not pairs:
        raise ValueError("no independently comparable interval pairs")
    inputs = pairs + controls
    baseline = json.loads(subprocess.check_output([str(args.baseline_python), __file__, "--grade"],
                          input=json.dumps(inputs).encode(), timeout=120))
    candidate = grade(inputs, args.reference_variables)
    for name, engine in [("baseline", baseline), ("candidate", candidate)]:
        counts = Counter()
        statuses = engine.pop("statuses")
        for record, status in zip(records, statuses[:len(records)], strict=True):
            record[name] = status
            if status in ("equivalent", "not_equivalent"):
                correct = (status == "equivalent") == record["equivalent"]
                counts["correct" if correct else "incorrect"] += 1
            else:
                counts["abstained"] += 1
        engine["counts"] = counts
        control_outcomes = statuses[len(records):]
        for record, status in zip(records, control_outcomes, strict=True):
            record[name + "_control"] = status
        engine["control_statuses"] = Counter(control_outcomes)
    report = dict(dataset=DATASET, revision=REVISION, split="all/train", shard_index=args.shard_index,
                  shard_sha256=sha.hexdigest(),
                  rows_scanned=scanned, generation=0, platform=platform.platform(), sympy=version("sympy"),
                  baseline=baseline, candidate=candidate, pairs=records)
    if args.reference_variables:
        report["variable_policy"] = "candidate configured from reference membership before timing; baseline uses x"
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(scanned, len(pairs), Counter(r["equivalent"] for r in records), baseline["counts"], candidate["counts"])


if __name__ == "__main__":
    if sys.argv[1:] == ["--grade"]:
        print(json.dumps(grade(json.load(sys.stdin.buffer))))
    else:
        main()
