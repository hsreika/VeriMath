"""Compare reviewed alternative keys with single-key rewards on OpenR1 and DROP."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from importlib.metadata import version
import json
from math import isqrt
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
from time import perf_counter_ns

from verimath.trl import make_reward, make_reward_from_columns

DROP_SHA = "f25f09a9e939e946dbb37799b3b3e2c2a9f7416e524017cc4a79780f2ba6edca"
BOX_ID = "f01f4378-4c7b-5947-bb61-849b79088da6"
DECIMAL = re.compile(r"[+-]?[0-9]+(?:\.[0-9]+)?")


def box_responses(shard):
    import pyarrow.parquet as pq
    from hashlib import file_digest

    with shard.open("rb") as source:
        assert file_digest(source, "sha256").hexdigest() == "fc09ca74674fdb9b2586b562ec494b94a80b90a899e3550492b952a213e7e7aa"
    # x(y-z)=3. For each positive divisor x, put y=z+d in the second equation.
    areas = []
    for x, d in [(1, 3), (3, 1)]:
        b, c = d - 2*x, 7 - x*d
        disc = b*b - 4*c
        if disc < 0 or isqrt(disc)**2 != disc:
            continue
        for sign in (-1, 1):
            n = -b + sign*isqrt(disc)
            if n > 0 and n % 2 == 0:
                z = n // 2
                y = z + d
                assert x*y == x*z + 3 and y*z == x*y + x*z - 7
                areas.append(2*(x*y + x*z + y*z))
    assert sorted(areas) == [22, 94]
    sample, = pq.read_table(shard, columns=["uuid", "answer", "generations"],
                            filters=[("uuid", "=", BOX_ID)]).to_pylist()
    assert sample["answer"] == "22"
    replies = sample["generations"]
    assert [re.search(r"\\boxed\{([0-9]+)\}\s*\\\]\s*$", r)[1] for r in replies] == ["22", "94"]
    return sorted(areas), replies


def box_answers(shard):
    areas, replies = box_responses(shard)
    grade = make_reward(unit="cm²")
    single = grade(replies, ["22"] * 2)
    both = grade(replies, [list(map(str, areas))] * 2)
    assert single == [1, 0] and both == [1, 1]
    return dict(uuid=BOX_ID, areas_cm2=areas, single_rewards=single, reviewed_rewards=both,
                response_sha256=[sha256(r.encode()).hexdigest() for r in replies])


def numeric_rows(path):
    raw = path.read_bytes()
    assert sha256(raw).hexdigest() == DROP_SHA
    data = json.loads(raw)
    rows = []
    total = 0
    for pid, passage in data.items():
        for qa in passage["qa_pairs"]:
            total += 1
            values = [a["number"].strip() for a in [qa["answer"], *qa["validated_answers"]]]
            if len(values) >= 2 and all(DECIMAL.fullmatch(v) for v in values):
                rows.append((pid, qa["query_id"], values))
    return rows, total


def time_rewards(path, modes):
    rows, total = numeric_rows(path)
    answers = [v[-1] for _, _, v in rows]
    keys = {"primary": [v[0] for _, _, v in rows], "earlier_annotations": [v[:-1] for _, _, v in rows]}
    grade = make_reward_from_columns(workers=1)
    times = {mode: [] for mode in modes}
    scores = {}
    for mode in modes:
        scores[mode] = grade(answers, keys[mode])
        for score, (_, qid, labels) in zip(scores[mode], rows, strict=True):
            use = labels[:-1] if mode == "earlier_annotations" else labels[:1]
            assert score == float(Fraction(labels[-1]) in map(Fraction, use)), qid
    for trial in range(12):
        for mode in (modes if trial % 2 == 0 else modes[::-1]):
            start = perf_counter_ns()
            got = grade(answers, keys[mode])
            elapsed = (perf_counter_ns() - start) / 1e6
            assert got == scores[mode]
            if trial:
                times[mode].append(elapsed)
    return dict(verimath=version("verimath"), total=total, numeric=len(rows),
                scores={mode: dict(matches=int(sum(vals)), sha256=sha256(bytes(map(int, vals))).hexdigest(),
                                   median_ms=median(times[mode]), trials_ms=times[mode]) for mode, vals in scores.items()})


def check_annotations(rows):
    # Two field-goal counts/distances and two personnel differences with explicit passage operands.
    brown = [53, 24, 40]
    reviewed = {"ac6ba235": len(brown), "121a8f57": brown[0] - brown[1],
                "31569900": 5389 - 3183, "bb086dd9": 5389 - 520}
    audit = []
    grade = make_reward()
    for passage, qid, values in rows:
        if qid[:8] not in reviewed:
            continue
        correct = reviewed[qid[:8]]
        distinct = list(dict.fromkeys(values))
        annotated = grade(distinct, [values] * len(distinct))
        adjudicated = grade(distinct, [str(correct)] * len(distinct))
        assert annotated == [1.] * len(distinct)
        assert adjudicated == [float(Fraction(v) == correct) for v in distinct]
        audit.append(dict(passage=passage, id=qid, primary=values[0], reviewed=correct,
                          submitted=distinct, all_annotation_rewards=annotated, reviewed_rewards=adjudicated))
    assert len(audit) == len(reviewed)
    return audit


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--primary-only":
        print(json.dumps(time_rewards(Path(sys.argv[2]), ["primary"])))
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("drop_dev", type=Path)
    parser.add_argument("openr1_shard0", type=Path)
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    baseline = json.loads(subprocess.check_output([args.baseline_python.resolve(), __file__, "--primary-only", args.drop_dev]))
    candidate = time_rewards(args.drop_dev, ["primary", "earlier_annotations"])
    assert baseline["scores"]["primary"]["sha256"] == candidate["scores"]["primary"]["sha256"]
    rows, _ = numeric_rows(args.drop_dev)
    report = dict(drop_dev_sha256=DROP_SHA, system=platform.platform(), processor=platform.processor(),
                  python=platform.python_version(), baseline=baseline, candidate=candidate,
                  number_of_annotations=dict(Counter(len(values) for _, _, values in rows)),
                  disagreeing_questions=sum(len(set(map(Fraction, v))) > 1 for _, _, v in rows),
                  annotation_audit=check_annotations(rows), openr1=box_answers(args.openr1_shard0))
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    for data in [baseline, candidate]:
        print(data["verimath"], data["numeric"], {m: (d["matches"], round(d["median_ms"], 3)) for m, d in data["scores"].items()})
    print("Box areas", report["openr1"]["areas_cm2"], "rewards", report["openr1"]["reviewed_rewards"])


if __name__ == "__main__":
    main()
