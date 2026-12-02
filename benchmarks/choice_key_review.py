"""Check a Polars key review against an independent index and reviewed math answers."""
import argparse
from collections import Counter, defaultdict
from fractions import Fraction
from hashlib import file_digest
from importlib.metadata import version
from itertools import combinations
import json
from math import comb, factorial, isqrt
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import pyarrow.parquet as pq

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples"))
from review_choice_keys import review_choice_keys

HASHES = [
    "b9e0ee4d72661e3d00002553fb210938f50528b42cc72809fde18b8119c96778",
    "99605f7d8e5b322445e6585cf6f1d0144f7e8e6f1e2f99672d40dc53fd3e61f5",
    "3bb85756cac23fe0b0aba0b9fd0567a73f075d5aa5511b8bd7499d1cd8dbb4d1",
]


def reference(paths):
    # The pinned AQuA files use the same single-character separator throughout.
    groups, exact = defaultdict(list), defaultdict(set)
    for split, path, expected_hash in zip(("train", "validation", "test"), paths, HASHES, strict=True):
        with path.open("rb") as stream:
            assert file_digest(stream, "sha256").hexdigest() == expected_hash
        rows = pq.read_table(path, columns=["question", "options", "correct"]).to_pylist()
        for index, row in enumerate(rows):
            options = row["options"]
            assert all(o.strip()[1] == ")" for o in options)
            mapping = {o.strip()[0]: o.strip()[2:].strip() for o in options}
            assert set(mapping) == set("ABCDE") and len(options) == 5
            key = row["correct"]
            exact[row["question"], tuple(options)].add(key)
            groups[row["question"], tuple(sorted(mapping.values()))].append((split, index, key, mapping[key]))
    repeats = [v for v in groups.values() if len(v) > 1]
    differences = [v for v in repeats if len({r[3] for r in v}) > 1]
    def labels(v):
        return len({r[2] for r in v}) > 1
    counts = dict(raw_order_conflicts=sum(len(v) > 1 for v in exact.values()),
                  repeated_groups=len(repeats), repeated_rows=sum(map(len, repeats)),
                  cross_split_groups=sum(len({r[0] for r in v}) > 1 for v in repeats),
                  letter_flags=sum(map(labels, repeats)), letter_flags_with_text_conflict=sum(map(labels, differences)))
    return differences, counts


def prism_faces():
    # Oblique integer coordinates in the triangular lattice. The middle
    # triangle shares any two sides with its neighbors, equivalent by symmetry.
    triangles = [((0, 0), (1, 0), (0, 1)), ((0, 0), (1, 0), (1, -1)), ((0, 0), (0, 1), (-1, 1))]
    counts = Counter(tuple(sorted(edge)) for triangle in triangles for edge in combinations(triangle, 2))
    boundary = defaultdict(list)
    for (a, b), n in counts.items():
        if n == 1:
            boundary[a].append(b)
            boundary[b].append(a)
    corners = sum((a[0]-x)*(b[1]-y) != (a[1]-y)*(b[0]-x)
                  for (x, y), (a, b) in boundary.items())
    return corners + 2


def reviewed_values():
    # The paper's "sum of two digits" item admits two source interpretations.
    multiples = [n for n in range(1, 101) if n % 9 == 0 and sum(map(int, str(n))) == 9]
    assert len(multiples) == 10 and len([v for v in multiples if v >= 10]) == 9
    breadth = Fraction(75 + 25, 5)
    speed = Fraction((100 - 64) * 1000, 3600)
    common = {n for n in range(1, 57) if 56 % n == 96 % n == 0}
    assert Fraction(16 + 15, 2) != Fraction(16*2 + 15, 3)
    # Product of n consecutive positive integers starting at k is n! times C(k+n-1,n).
    assert all(comb(k+n-1, n)*factorial(n) == factorial(k+n-1)//factorial(k-1)
               for k in range(1, 20) for n in range(1, 15))
    roots = (3 - isqrt(36), 3 + isqrt(36))
    assert all(x*(x-6) == 27 for x in roots)
    guests = Fraction(6 + 2 - 4, 6 - 5)
    assert 5*guests + 2 == 6*(guests-1) + 4
    return {5497: None, 7567: f"{2*breadth} cm", 15995: str(prism_faces()), 25388: f"{40*speed} meters",
            26663: "n!", 30250: str(len(common)), 33352: "Cant be computed", 36399: str(sum(roots)),
            64232: f"{guests}."}


def labelled_report(path, python, rows):
    path.write_text("".join(json.dumps(r)+"\n" for r in rows), encoding="utf8")
    run = subprocess.run([python, "-Im", "verimath", "check-labels", path], capture_output=True, timeout=90)
    assert run.returncode in (0, 1), run.stderr
    return json.loads(run.stderr), [json.loads(line) for line in run.stdout.splitlines()], run.returncode


def check_keys(groups, train, python):
    by_row = pq.read_table(train, columns=["options", "correct", "rationale"])
    values = reviewed_values()
    assert {g[0][1] for g in groups} == values.keys()
    local, repaired, reviewed, natural = [], [], [], []
    for group in groups:
        value = values[group[0][1]]
        for split, index, key, original in group:
            assert split == "train"
            row, = by_row.slice(index, 1).to_pylist()
            assert row["correct"] == key
            options = {o.strip()[0]: o.strip()[2:].strip() for o in row["options"]}
            correct = None
            if value is not None:
                correct, = [letter for letter, text in options.items() if text == value]
                for letter in options:
                    item = dict(id=f"{index}-{letter}", choices="ABCDE", expected=key, actual=letter,
                                is_correct=(letter == correct))
                    local.append(item)
                    repaired.append(dict(item, expected=correct))
                letter = re.search(r"(?<!\w)([A-E])\)?\.?\s*\Z", row["rationale"])
                if letter:
                    natural.append((correct, dict(id=index, choices="ABCDE", completion=True, expected=key,
                                                  actual=row["rationale"], is_correct=(letter[1] == correct))))
            reviewed.append(dict(row=index, source_key=key, source_text=original,
                                 reviewed_key=correct, reviewed_text=value))
    reports = {}
    with TemporaryDirectory() as directory:
        path = Path(directory) / "responses.jsonl"
        for name, rows in (("source_keys", local), ("reviewed_keys", repaired)):
            reports[name], issues, code = labelled_report(path, python, rows)
            assert code == int(name == "source_keys")
            oracle = [(r["id"], "false_accept" if not r["is_correct"] else "false_reject")
                      for r in rows if (r["expected"] == r["actual"]) != r["is_correct"]]
            assert [(r["id"], r["finding"]) for r in issues] == oracle
        # Original rationales with a readable final letter, including ones the
        # engine abstains on. The mathematics and independent reader set is_correct.
        originals = {}
        for name in ("source_keys", "reviewed_keys"):
            rows = [dict(row, expected=correct) if name == "reviewed_keys" else row for correct, row in natural]
            originals[name], _, _ = labelled_report(path, python, rows)
        assert originals["source_keys"]["counts"] == dict(correct_accept=5, false_accept=3, ungraded_correct=5,
                                                          ungraded_incorrect=4)
        assert originals["reviewed_keys"]["counts"] == dict(correct_accept=5, correct_reject=3, ungraded_correct=5,
                                                            ungraded_incorrect=4)
    return reviewed, reports, originals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", type=Path, nargs=3, metavar="PARQUET", help="train, validation, test, in order")
    parser.add_argument("--check-labels-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    groups, baseline = reference(args.files)
    reference_rows = [[(i, k, v) for split, i, k, v in g] for g in groups]
    samples = []
    for trial in range(12):
        start = perf_counter_ns()
        issues, counts = review_choice_keys(args.files)
        elapsed = (perf_counter_ns()-start)/1e6
        assert [[(r["row"], r["key"], r["value"]) for r in g["rows"]] for g in issues] == reference_rows
        assert all(r["source"] == str(args.files[0]) for g in issues for r in g["rows"])
        assert all(counts[k] == baseline[k] for k in ("repeated_rows", "repeated_groups"))
        if trial:
            samples.append(elapsed)
    reviewed, controls, originals = check_keys(groups, args.files[0], args.check_labels_python.resolve())
    statuses = {r["row"]: r["rationale_status"] for g in issues for r in g["rows"]}
    for row in reviewed:
        row["rationale_status"] = statuses[row["row"]]
    timing = dict(median_ms=median(samples), p95_ms=max(samples), samples_ms=samples)
    report = dict(revision="33301c6a050c96af81f63cad5562cb5363e88971", sha256=HASHES,
                  os=platform.platform(), python=platform.python_version(),
                  versions={k:version(k) for k in ("verimath", "polars", "pyarrow")},
                  label_checker=subprocess.check_output([args.check_labels_python, "-Im", "verimath", "--version"],
                                                        text=True).strip(),
                  summary=counts, comparison=baseline, reviewed=reviewed, controls=controls,
                  original_rationales=originals, timing=timing)
    args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf8")
    print(json.dumps(counts))
    print("Reference-letter comparison:", baseline)
    print("Source keys:", controls["source_keys"], "\nReviewed keys:", controls["reviewed_keys"])
    print("Original rationales:", originals)
    print(f"Median {median(samples):.2f} ms, p95 {max(samples):.2f} ms for the three files")


if __name__ == "__main__":
    main()
