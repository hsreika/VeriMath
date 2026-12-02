"""Time complete labelled responses through installed wheels with warm reference caches."""
from collections import Counter
from importlib.metadata import version
import logging
from statistics import median
from time import perf_counter_ns


def measure(engine, groups, answer_type):
    if engine == "math-verify":
        from math_verify import parse, verify
        logging.getLogger("math_verify").setLevel(logging.ERROR)
        ver = version("math-verify")
        keys = {}
        def grade(row):
            key = row["expected"]
            if key not in keys:
                keys[key] = parse("$" + key.strip() + "$", fallback_mode="no_fallback", parsing_timeout=None)
            text = row["actual"].strip()
            if text.startswith("<think>"):
                _, close, text = text.partition("</think>")
                if not close:
                    return None
            actual = parse(text, fallback_mode="no_fallback", parsing_timeout=None)
            return bool(verify(keys[key], actual, timeout_seconds=None)) if keys[key] and actual else None
    else:
        from verimath import Verifier
        ver = version("verimath")
        grader = Verifier(completion=True, **({"answer_type": answer_type} if engine == answer_type else {}))
        def grade(row):
            return grader.verify(row["expected"], row["actual"]).equivalent

    result = {"version": ver}
    for name, rows in groups.items():
        decisions = [grade(row) for row in rows]
        counts = Counter()
        for row, decision in zip(rows, decisions, strict=True):
            truth = row["label"]
            if truth is None:
                outcome = "unlabelled_abstention" if decision is None else "unlabelled_decision"
            elif decision is None:
                outcome = "ungraded_match" if truth else "ungraded_difference"
            elif truth == decision:
                outcome = "accepted_match" if truth else "rejected_difference"
            else:
                outcome = "incorrect_credit" if decision else "incorrect_penalty"
            counts[outcome] += 1
        result[name] = {"counts": counts, "decisions": decisions}
    timings = []
    for _ in range(21):
        start = perf_counter_ns()
        observed = [grade(row) for row in groups["field"]]
        timings.append(perf_counter_ns() - start)
        if observed != result["field"]["decisions"]:
            raise ValueError("decisions changed during timing")
    result.update(samples_ns=timings, median_ms=median(timings)/1e6, p95_ms=sorted(timings)[19]/1e6)
    return result
