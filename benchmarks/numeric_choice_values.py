"""Check numeric-choice rewards against exact fractions in the three AQuA splits."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import file_digest
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
from statistics import median
import sys
from time import perf_counter_ns

import pyarrow.parquet as pq

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples"))
from trl_numeric_choices import make_numeric_choice_reward
from verimath import Verifier


LABELS = "ABCDE"
NUMERAL = re.compile(r"[+-]?[0-9]+(?:/[0-9]+|\.[0-9]+)?")
HASHES = (
    "b9e0ee4d72661e3d00002553fb210938f50528b42cc72809fde18b8119c96778",
    "99605f7d8e5b322445e6585cf6f1d0144f7e8e6f1e2f99672d40dc53fd3e61f5",
    "3bb85756cac23fe0b0aba0b9fd0567a73f075d5aa5511b8bd7499d1cd8dbb4d1",
)
# Downstream boat speed, raffle tickets with hundreds digit 2, termite-ridden
# homes still standing, and odd faces on a fair die. See the four derivations.
REVIEWED = {195: Fraction(20 + 7), 2644: Fraction(100, 350), 5723: Fraction(1, 3) * Fraction(3, 5),
            5777: Fraction(3, 6)}


def check(paths):
    counts = Counter()
    findings, reviewed, timed = [], [], []
    grades = {name: make_numeric_choice_reward(2, choices=LABELS, score_by=name) for name in ("label", "value")}
    completion = Verifier(choices=LABELS, completion=True)
    for split, path, digest in zip(("train", "validation", "test"), paths, HASHES, strict=True):
        with path.open("rb") as stream:
            assert file_digest(stream, "sha256").hexdigest() == digest
        index = -1
        for batch in pq.ParquetFile(path).iter_batches(batch_size=512, columns=["question", "options", "correct", "rationale"]):
            for item in batch.to_pylist():
                index += 1
                counts["rows"] += 1
                options = [s.strip() for s in item["options"]]
                assert [s[:2] for s in options] == [letter + ")" for letter in LABELS]
                values = tuple(s[2:].strip() for s in options)
                if any(len(s) > 64 or not NUMERAL.fullmatch(s) for s in values):
                    continue
                try:
                    numbers = tuple(map(Fraction, values))
                except ZeroDivisionError:
                    continue
                counts["numeric_tables"] += 1
                key = item["correct"]
                reference = numbers[LABELS.index(key)]
                accepted = [letter for letter, num in zip(LABELS, numbers, strict=True) if num == reference]
                # Each control selects one real option and supplies its displayed number.
                args = ([f"{letter}. {n}" for letter, n in zip(LABELS, values, strict=True)], [[2]] * 5,
                        [key] * 5, [values] * 5)
                expected = {"label": [float(letter == key) for letter in LABELS],
                            "value": [float(letter in accepted) for letter in LABELS]}
                for name, grade in grades.items():
                    assert grade(*args) == expected[name], (split, index, name)
                if len(accepted) > 1:
                    counts["additional_credited_labels"] += len(accepted) - 1
                    counts["distinct_spellings"] += len({values[LABELS.index(s)] for s in accepted}) > 1
                    counts["rationales_selecting_alternate"] += any(
                        completion.verify(s, item["rationale"]).equivalent is True for s in accepted if s != key)
                    findings.append([split, index, key, "".join(accepted)])
                    timed.append((args, expected))
                if split == "train" and index in REVIEWED:
                    assert reference == REVIEWED[index] and len(accepted) > 1
                    reviewed.append([item["question"], list(values), key])
                if split == "train" and index == 16690:
                    # Eight white balls out of fourteen. Neither label for 1/3 is correct.
                    assert LABELS[numbers.index(Fraction(8, 14))] == "C" and accepted == ["B", "E"]
    assert len(reviewed) == len(REVIEWED)
    samples = {name: [] for name in grades}
    for trial in range(8):
        for name in (("label", "value") if trial % 2 == 0 else ("value", "label")):
            start = perf_counter_ns()
            scores = [grades[name](*args) for args, _ in timed]
            duration = perf_counter_ns() - start
            assert scores == [expected[name] for _, expected in timed]
            if trial:
                samples[name].append(duration)
    return dict(packages={n: version(n) for n in ("verimath", "pyarrow")}, python=platform.python_version(),
                platform=platform.platform(), counts=dict(counts), matches=findings, elapsed_ns=samples), reviewed


def expected_scores(sample, options, key):
    reply = sample["reply"]
    if sample["ids"][-1:] != [2] or len(reply) > 256:
        return None, None
    text = reply.strip()
    for prefix in ("final answer:", "answer:", "the correct answer is", "the answer is"):
        if text[:len(prefix)].isascii() and text[:len(prefix)].lower() == prefix:
            text = text[len(prefix):].lstrip(" \t")
            break
    text = text.removesuffix(".")
    letter = text[:1]
    if not letter or letter not in LABELS:
        return None, None
    selected = Fraction(options[LABELS.index(letter)])
    tail = text[1:]
    if tail:
        if not tail.startswith((". ", ".\t")):
            return None, None
        value = tail[1:].lstrip(" \t")
        if not NUMERAL.fullmatch(value):
            return None, None
        try:
            if Fraction(value) != selected:
                return None, None
        except ZeroDivisionError:
            return None, None
    return float(letter == key), float(selected == Fraction(options[LABELS.index(key)]))


def compare_training(paths, questions):
    label, value = [json.loads(path.read_bytes()) for path in paths]
    assert label["score_by"] == "label" and value["score_by"] == "value"
    assert label["choices"] == value["choices"] == LABELS
    assert label["questions"] == value["questions"] == questions
    assert label["weights_sha256"] == value["weights_sha256"]
    runs = []
    for left, right in zip(label["runs"], value["runs"], strict=True):
        assert left["seed"] == right["seed"] and left["packages"] == right["packages"]
        rows = []
        for a, b in zip(left["samples"], right["samples"], strict=True):
            for field in ("question", "reply", "ids", "ended"):
                assert a[field] == b[field], (left["seed"], field)
            _, options, key = questions[a["question"]]
            assert (a["score"], b["score"]) == expected_scores(a, options, key)
            rows.append(dict(question=a["question"], reply=a["reply"], ids=a["ids"], label_score=a["score"],
                             value_score=b["score"], label_advantage=a["advantage"], value_advantage=b["advantage"]))
        assert len(rows) == 6 * len(questions)
        runs.append(dict(seed=left["seed"], samples=rows,
                         label_weight_change=left["max_query_weight_change"], value_weight_change=right["max_query_weight_change"],
                         label_training_ns=left["training_ns"], value_training_ns=right["training_ns"]))
        print(f"Seed {left['seed']}: {sum(r['label_score'] != r['value_score'] for r in rows)} changed rewards, "
              f"{sum(r['label_advantage'] != r['value_advantage'] for r in rows)} changed advantages")
    return dict(weights_sha256=label["weights_sha256"], packages=label["runs"][0]["packages"],
                gpu=label["runs"][0]["gpu"], questions=questions, runs=runs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("parquet", type=Path, nargs=3, metavar="PARQUET", help="train, validation, then test")
    parser.add_argument("--questions-out", type=Path, help="write the four reviewed questions for the trainer")
    parser.add_argument("--training", type=Path, nargs=2, metavar=("LABEL", "VALUE"),
                        help="compare the trainer's two reports on these four questions")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    report, questions = check(args.parquet)
    print(report["counts"])
    print(f"{len(report['matches'])} tables repeat the keyed value.")
    for name, samples in report["elapsed_ns"].items():
        print(f"Median for {len(report['matches']) * 5} completed selections, {name}: {median(samples)/1e6:.3f} ms")
    if args.training:
        report["training"] = compare_training(args.training, questions)
    if args.questions_out:
        args.questions_out.write_text(json.dumps(dict(choices=LABELS, questions=questions), indent=2) + "\n", encoding="utf8")
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
