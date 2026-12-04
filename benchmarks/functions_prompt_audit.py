"""Compare the newly rejected development boxes and lost verdict with source-derived answers."""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
from itertools import islice
import json
from pathlib import Path

from mpmath import iv
import sympy as sp

from functions_milestone_review import compare_values, prime_logs, scalar
from openr1_compare import DECISIONS, HERE, verified_partition
from openr1_full import question_id, source
from radicals import final_box


def derived():
    r, ln, sqrt = sp.Rational, sp.log, sp.sqrt
    acos, asin = sp.acos, sp.asin
    # Every calculation and the required interpretation are described in the accompanying report.
    def angle(u, v):
        return acos(abs(u.dot(v))/(u.norm()*v.norm()))

    opp = acos(abs(337+337-400-400)/r(2*15*15))
    b, e, s, f = map(sp.Matrix, [(1,-1,-1), (0,0,1), (-1,-1,1), (0,0,-1)])
    tetra = angle(sp.Matrix([-1,-1,-4]), sp.Matrix([4,1,-1]))
    apothem, normal = sp.Matrix([-r(1,2),0,-1]), sp.Matrix([sqrt(3),3,sqrt(3)])
    base_log = ln(5)/(2*ln(2)-3*ln(5))
    return {
        (0, 5834): sqrt(24*25*26*27+1),
        (0, 10517): ln(3)/ln(r(5,6)),
        (1, 3372): ln(2)-2*ln(1+r(1,2)**2),
        (1, 5886): (6*ln(14)-ln(2401))/(4*ln(14)-ln(49)),
        (2, 7785): (asin(sqrt(r(1,9))), asin(sqrt(r(8,9)))),
        (5, 1455): opp, (10, 4745): opp, (15, 4130): opp,
        (5, 2908): angle(e-b, f-s),
        (5, 2954): acos(r(2-1,2+1)),
        (7, 7233): acos(abs(-r(15,2)-25-r(15,2))/49),
        (8, 9064): r(5,18)+r(1,18)+r(2,9)*ln(2),
        (11, 8734): base_log, (12, 6548): base_log,
        (13, 1650): None,
        (14, 5747): asin(abs(apothem.dot(normal))/(apothem.norm()*normal.norm())),
        (15, 4534): tetra,
        (17, 7522): ln(r(12,5)**2-5)/(r(3,25)*ln(r(3,25))),
        (17, 9436): acos(r(1,3)/sqrt(1+r(1,3))),
        (18, 11115): 2*ln(1+r(1,2))-r(1,2),
    }


def matches(text, solutions):
    if solutions is None:
        return None
    if not isinstance(solutions, tuple):
        solutions = (solutions,)
    results = [compare_values(scalar(text), prime_logs(x)) for x in solutions]
    if not DECISIONS.issuperset(results):
        raise ValueError("could not independently resolve an audited comparison")
    return "equivalent" in results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("changes", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    iv.dps = 35
    cases = defaultdict(lambda: defaultdict(dict))
    for line in args.changes.read_bytes().splitlines():
        row = json.loads(line)
        if row["after"] == "not_equivalent" or row["before"] in DECISIONS:
            group = cases[row["shard"]][row["row"]]
            assert row["generation"] not in group
            group[row["generation"]] = row
    solutions = derived()
    assert set(solutions) == {(s, i) for s, rows in cases.items() for i in rows}
    manifest = json.loads((HERE/"openr1-v010-shards.json").read_bytes())
    baseline = json.loads((HERE/"algebra-milestone-replay.json").read_bytes())
    paths, development = verified_partition(args.directory, manifest, baseline)
    outcomes, reviewed = Counter(), []
    for shard, rows in sorted(cases.items()):
        for i, data in enumerate(islice(source(paths[shard], ["problem", "answer", "generations"]), max(rows)+1)):
            if i not in rows:
                continue
            assert question_id(data["problem"]) in development
            truth = solutions[shard, i]
            key_agrees = matches(data["answer"], truth)
            answers = []
            for g, change in sorted(rows[i].items()):
                text = data["generations"][g]
                assert text == change["actual"] and data["answer"] == change["key"]
                box = final_box(text)
                agrees = matches(box, truth)
                if truth is None:
                    label = "figure unavailable"
                elif (shard, i) == (1, 5886):
                    assert box == "56" and r"\log_{28}56" in "".join(text.split("</think>")[-1].split())
                    label = "requested expression in prose, parameter in box"
                elif isinstance(truth, tuple):
                    assert agrees and key_agrees
                    label = "another valid branch for an underdetermined question"
                elif change["after"] not in DECISIONS:
                    assert agrees and key_agrees
                    label = "correct fill-in moved to review"
                else:
                    label = "box solves question" if agrees else "box differs from solution"
                outcomes[label] += 1
                answers.append(dict(generation=g, status=change["after"], outcome=label,
                                    box_matches_a_solution=agrees, response_sha256=sha256(text.encode()).hexdigest()))
            reviewed.append(dict(shard=shard, row=i, key_matches_a_solution=key_agrees,
                                 problem_sha256=sha256(data["problem"].encode()).hexdigest(), submissions=answers))
    assert outcomes.total() == 25 and len(reviewed) == len(solutions)
    report = dict(revision=manifest["revision"], outcomes=outcomes, questions=reviewed)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True)+"\n", encoding="utf-8")
    print(outcomes)


if __name__ == "__main__":
    main()
