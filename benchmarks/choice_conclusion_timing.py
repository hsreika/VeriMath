"""Time single-worker choice extraction on 32 arithmetically labeled submissions."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import random
import subprocess
import sys


def examples(framing="mapping"):
    rng = random.Random(228280)
    rows = []
    for a in range(-3, 13):
        answer = a * a + 5
        values = [answer + k for k in (0, -1, 2, 4)]
        rng.shuffle(values)
        for value in (answer, answer - 1):
            key = "ABCD"[values.index(answer)]
            submitted = "ABCD"[values.index(value)]
            text = rf"The value of \(({a})^2+5\) is \({value}\), which corresponds to option \(\boxed{{{submitted}}}\)."
            if framing == "statement":
                noun = ("statement", "conclusion", "proposition")[a % 3]
                text = f"The calculation gives {value}.\nThus, the correct {noun} is " + rf"\(\boxed{{{submitted}}}\)."
            if framing == "computed":
                text = rf"We obtain \(({a})^2+5={value}\). The correct answer is \(\boxed{{{submitted}}}\)."
            if framing in ("review", "negative-review"):
                # Propositions assert equality in a positive review and inequality
                # in a negative review. Exactly one has the requested truth value.
                affirmative = framing == "review"
                judgments = [
                    f"Option {letter} is {'correct' if (candidate == value) == affirmative else 'incorrect'}."
                    for letter, candidate in zip("ABCD", values, strict=True)
                ]
                adjective = "correct" if affirmative else "incorrect"
                text = "\n".join([*judgments, rf"Thus, the {adjective} calculation is \(\boxed{{{submitted}}}\)."])
            rows.append((key, text, value == answer))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--framing", choices=["mapping", "statement", "computed", "review", "negative-review"],
                        default="mapping")
    parser.add_argument("--worker", choices=["verimath", "math-verify"])
    parser.add_argument("--previous-python", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    from trig import worker
    rows = examples(args.framing)
    if args.worker:
        if args.worker == "verimath":
            from verimath import Verifier
            v = Verifier(choices="ABCD", completion=True, workers=1, cache_size=0)
            grade = lambda k, t: v.verify(k, t).equivalent
        else:
            from math_verify import StringExtractionConfig, parse, verify
            config = [StringExtractionConfig(strings=tuple("ABCD"), lowercase=False)]
            def read(t):
                return parse(t, extraction_config=config, fallback_mode="no_fallback",
                             parsing_timeout=None, raise_on_error=True)
            def grade(k, t):
                key, actual = read(k), read(t)
                return verify(key, actual, timeout_seconds=None, raise_on_error=True) if key and actual else None
        print(json.dumps(worker(args.worker, rows, 5, grade)))
        return
    if not args.previous_python or not args.output:
        parser.error("provide --previous-python and --output")
    report = dict(pairs=len(rows), positive=sum(t for _, _, t in rows), rounds=5,
                  platform=platform.platform(), python=platform.python_version(), cpu=platform.processor(),
                  inputs_sha256=sha256(json.dumps(rows).encode()).hexdigest(), runs={})
    for name, exe, engine in [("previous", args.previous_python, "verimath"), ("development", sys.executable, "verimath"),
                              ("math-verify", sys.executable, "math-verify")]:
        report["runs"][name] = json.loads(subprocess.check_output([exe, __file__, "--worker", engine, "--framing", args.framing], timeout=180))
    if report["runs"]["development"]["outcomes"] != {"correct": len(rows)}:
        raise ValueError(report["runs"]["development"])
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
