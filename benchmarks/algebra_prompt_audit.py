"""Compare all newly rejected development boxes with solutions derived from the original prompts."""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
from itertools import islice
import json
from pathlib import Path

import sympy as sp

from algebra_milestone_review import X, solution_set
from openr1_compare import HERE, digest
from openr1_full import source
from radicals import final_box


def log_ratio_range(a, b, scale):
    # With base a/b > 0 and != 1, log_base(ab/scale^2) >= 1
    # iff (base-1)(b^2-scale^2) >= 0. Multiply by positive b^2.
    return sp.reduce_inequalities([a*b > 0, sp.Ne(a-b, 0),
                                   (a-b)*b*(b*b-scale**2) >= 0], X).as_set()


def derived_answers():
    # The intermediate inequalities are derived in algebra-milestone.md.
    x, oo, root, I = X, sp.oo, sp.sqrt, sp.Interval
    return {
        (1, 7178): sp.reduce_inequalities([4+3*x*x >= 9, x >= -sp.Rational(13, 6), x <= 2], x).as_set(),
        (1, 7759): I(-oo, -2) | I.Ropen(-1, (root(13)-1)/6),
        (5, 595): sp.reduce_inequalities([x*x < 18, x*x >= 9], x).as_set(),
        (8, 1988): sp.reduce_inequalities([x > 0, x*x < 8, x*x >= 2], x).as_set(),
        (11, 5755): sp.solve_univariate_inequality(x*x >= 8, x, relational=False),
        (12, 4719): sp.reduce_inequalities([(x+1)**2 > 4, (x+1)**2 < 16], x).as_set(),
        (12, 6023): None,  # The condition on f needs the missing graph.
        (12, 9005): sp.S.Reals - I(2-root(2), 2+root(2)),
        (12, 10454): sp.reduce_inequalities([1+x-x*x <= 0, 4-2*x-x*x <= 0], x).as_set(),
        (13, 1684): log_ratio_range(x*x-3, 6*x-12, 5),
        (13, 10868): log_ratio_range(x*x-6, 4*x-10, 3),
        (15, 1700): sp.solveset(560*(1+x)**2 - 830, x, domain=sp.S.Reals),
        (17, 214): I.open(0, 1) | (I.open(1, 2) & sp.solve_univariate_inequality(
            (x+1)*(2-x) < 1, x, relational=False)),
        (17, 10827): sp.solve_univariate_inequality(x*x > 8, x, relational=False),
    }


def agrees(answer, expected):
    empty = solution_set(answer).symmetric_difference(expected).is_empty
    if empty is None:
        raise ValueError("independent comparison did not resolve")
    return bool(empty)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("development_changes", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    manifest = json.loads((HERE/"openr1-v010-shards.json").read_bytes())
    cases = defaultdict(lambda: defaultdict(dict))
    for line in args.development_changes.read_bytes().splitlines():
        r = json.loads(line)
        if r["after"] == "not_equivalent":
            group = cases[r["shard"]][r["row"]]
            assert r["generation"] not in group
            group[r["generation"]] = r
    expected = derived_answers()
    assert set(expected) == {(shard, i) for shard, rows in cases.items() for i in rows}
    counts, reviewed = Counter(), []
    for shard, rows in sorted(cases.items()):
        assert shard != 18
        entry = manifest["shards"][shard]
        path = args.directory / Path(entry["path"]).name
        assert digest(path) == entry["sha256"]
        for i, data in enumerate(islice(source(path, ["problem", "answer", "generations"]), max(rows)+1)):
            if i not in rows:
                continue
            truth = expected[shard, i]
            key = data["answer"]
            key_agrees = None if truth is None else agrees(key, truth)
            answers = []
            for j, r in sorted(rows[i].items()):
                response = data["generations"][j]
                assert r["key"] == key and r["actual"] == response
                answer = final_box(response)
                assert answer is not None
                box_agrees = None if truth is None else agrees(answer, truth)
                label = ("missing figure" if truth is None else
                         "box matches problem" if box_agrees else "box differs from problem")
                counts[label] += 1
                answers.append(dict(generation=j, box_matches_problem=box_agrees,
                                    response_sha256=sha256(response.encode()).hexdigest()))
            reviewed.append(dict(shard=shard, row=i, problem_sha256=sha256(data["problem"].encode()).hexdigest(),
                                 key_matches_problem=key_agrees, submissions=answers))
    assert counts.total() == 20 and len(reviewed) == 14
    args.output.write_text(json.dumps(dict(revision=manifest["revision"], outcomes=counts, reviewed=reviewed),
                                      indent=2) + "\n", encoding="utf-8")
    print(counts)


if __name__ == "__main__":
    main()
