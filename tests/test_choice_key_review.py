import json
from pathlib import Path
import subprocess
import sys

import pytest

pl = pytest.importorskip("polars")
from examples.review_choice_keys import review_choice_keys


def test_permuted_keys_across_files_preserve_row_identity(tmp_path):
    left, right = [tmp_path / name / "items.parquet" for name in ("a", "b")]
    for path in (left, right):
        path.parent.mkdir()
    pl.DataFrame({
        "question": ["same", "changed options", "wrong", "wrong", "same value", "same question?"],
        "options": [["A)x", "B)y"], ["A)a|b", "B)c"], ["B) 20 cm ", "A)40 cm"],
                    ["A)20 cm", "B)40 cm"], ["A)x", "B)x", "C)y"], ["A)x", "B)y"]],
        "correct": ["B", "A", "B", "B", "A", "A"],
        "rationale": ["B", "", "Answer: B", "Answer: A", None, ""],
    }).write_parquet(left, row_group_size=2)
    pl.DataFrame({
        "question": ["same", "changed options", "wrong", "same value", "same question?", "Same question?"],
        "options": [["A:y", "B:x"], ["A)a", "B)b|c"], ["A.40 cm", "B.20 cm"],
                    ["A)y", "B)x", "C)x"], ["A)x", "B)y", "C)y"], ["A)x", "B)y"]],
        "correct": ["A", "B", "A", "C", "B", "B"],
    }).write_parquet(right)
    findings, counts = review_choice_keys([left, right])
    assert counts == dict(rows=12, repeated_groups=3, repeated_rows=7, conflicting_groups=1, flagged_rows=3)
    group, = findings
    assert (group["question"], group["option_texts"]) == ("wrong", ["20 cm", "40 cm"])
    assert [(r["source"], r["row"], r["key"], r["value"], r["rationale_status"]) for r in group["rows"]] == [
        (str(left), 2, "B", "20 cm", "equivalent"), (str(left), 3, "B", "40 cm", "not_equivalent"),
        (str(right), 2, "A", "40 cm", None),
    ]
    script = Path(__file__).resolve().parents[1] / "examples/review_choice_keys.py"
    cmd = [sys.executable, str(script)]
    for inputs, expected in [([left, right], 1), ([right], 0), ([right, right], 2)]:
        run = subprocess.run([*cmd, *inputs], cwd=tmp_path, capture_output=True)
        assert run.returncode == expected, run.stderr
        if expected == 1:
            assert json.loads(run.stdout) == group and json.loads(run.stderr) == counts
        else:
            assert not run.stdout


def test_invalid_keys_are_reported_even_in_unique_questions(tmp_path):
    path = tmp_path / "data.parquet"
    for question, options, key in [
        ("only", ["A)x", "A)y"], "A"), ("only", ["A)x", "B)y"], "C"),
        ("only", ["A)x", "bad"], "A"), ("only", ["A)x", "B)  "], "A"),
        ("only", ["A)x", None], "A"), (" ", ["A)x", "B)y"], "B"),
    ]:
        pl.DataFrame({"question": ["first", question], "options": [["A)x", "B)y"], options],
                      "correct": ["A", key]}).write_parquet(path)
        with pytest.raises(ValueError, match=r"data\.parquet row 1"):
            review_choice_keys([path])
