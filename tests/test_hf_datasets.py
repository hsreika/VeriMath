"""Exercise the installed adapter against Datasets' Arrow writer and map cache."""
import json
import multiprocessing
import os
from pathlib import Path
import subprocess
import sys

import pytest

datasets = pytest.importorskip("datasets")
from verimath import Verifier
from verimath.hf_datasets import grade_dataset


def test_multivariate_rubric_column():
    data = datasets.Dataset.from_dict({"expected": ["x+y", "width*height"], "actual": ["y+x", "width+height"],
                                       "names": ["x,y", "width,height"]})
    graded = grade_dataset(data, rubric_columns={"variables": "names"})
    assert [r["status"] for r in graded["verdict"]] == ["equivalent", "not_equivalent"]


def test_declared_assignment_columns():
    data = datasets.Dataset.from_dict({"expected": ["p=1,q=0"]*2,
        "actual": ["q=0,p=1", "p=1"], "fields": ["p,q", "p,q"]})
    graded = grade_dataset(data, rubric_columns={"assignments": "fields"})
    assert [r["status"] for r in graded["verdict"]] == ["equivalent", "inconclusive"]


def test_mixed_rubrics_match_full_cli_verdicts_in_order(tmp_path):
    source = Path(__file__).resolve().parents[1] / "examples/grading-rubrics.jsonl"
    rows = [json.loads(line) for line in source.read_text(encoding="utf-8").splitlines()]
    names = {name for row in rows for name in row}
    data = datasets.Dataset.from_dict({name: [row.get(name) for row in rows] for name in names})
    data = data.rename_column("unit", "question_unit")
    rules = {name: name for name in ("require_unit", "extraction", "answer_type", "abs_tol", "variable", "choices")}
    rules["unit"] = "question_unit"
    result = grade_dataset(data, rubric_columns=rules, batch_size=5, num_proc=2)
    cli = subprocess.run([sys.executable, "-Im", "verimath", "batch", source],
                         capture_output=True, check=True, cwd=tmp_path)
    for graded, raw in zip(result, cli.stdout.splitlines(), strict=True):
        cli_row = json.loads(raw)
        assert graded["id"] == cli_row["id"]
        verdict = graded["verdict"].copy()
        expected = {"equivalent": True, "not_equivalent": False, "review": None}
        assert verdict.pop("equivalent") is expected[graded["expected_decision"]]
        assert verdict == cli_row["result"]


def test_mapped_defaults_alternatives_and_cache_identity(tmp_path):
    raw = datasets.Dataset.from_dict({
        "expected": [["1", "2"], ["1", "2"], ["3", "1/0"]], "actual": ["Final answer: 2", "2", "3"],
        "policy": [None, "strict", "strict"], "must_label": [None, False, False],
        "other_policy": ["strict", "strict", "strict"],
    })
    raw.save_to_disk(tmp_path / "source")
    ds = datasets.load_from_disk(tmp_path / "source")
    defaults = dict(alternatives=True, unit="m", require_unit=True, completion=True)
    rules = {"extraction": "policy", "require_unit": "must_label"}
    result = grade_dataset(ds, rubric_columns=rules, **defaults)
    assert [(v["reference_index"], v["equivalent"], v["side"]) for v in result["verdict"]] == [
        (1, None, "actual"), (2, True, None), (2, None, "expected")]
    file = Path(result.cache_files[0]["filename"])
    os.utime(file, (1_600_000_000, 1_600_000_000))
    cached = grade_dataset(ds, rubric_columns=dict(reversed(list(rules.items()))), **defaults)
    assert cached.cache_files == result.cache_files and file.stat().st_mtime == 1_600_000_000
    changed = grade_dataset(ds, rubric_columns={**rules, "extraction": "other_policy"}, **defaults)
    assert changed.cache_files != result.cache_files and changed[0]["verdict"] != result[0]["verdict"]


def test_rubric_columns_only_read_selected_settings():
    ds = datasets.Dataset.from_dict({"expected": ["2", "2"], "actual": ["2", "2"],
                                     "units": ["m", "m"], "mandatory": [False, True],
                                     "choices": ["not an alphabet", "not an alphabet"]})
    result = grade_dataset(ds, require_unit=True,
                           rubric_columns={"unit": "units", "require_unit": "mandatory"})
    assert [v["equivalent"] for v in result["verdict"]] == [True, None]
    assert [v["equivalent"] for v in grade_dataset(ds)["verdict"]] == [True, True]
    empty = ds.select([])
    assert grade_dataset(empty, require_unit=True, rubric_columns={"unit": "units"}).features["verdict"] == result.features["verdict"]
    with pytest.raises(TypeError):
        grade_dataset(empty, unsupported_option=True, rubric_columns={"unit": "units"})
    for mapping, error, message in [
            (["units"], TypeError, "must map"), ({"workers": "units"}, ValueError, "unknown per-row"),
            ({"abs_tol": "missing"}, ValueError, "missing rubric column")]:
        with pytest.raises(error, match=message):
            grade_dataset(ds.select([]), rubric_columns=mapping)
    for name, value, error in [("require_unit", "false", TypeError), ("unit", [], TypeError),
                               ("extraction", "unknown", ValueError), ("abs_tol", "1" * 257, ValueError)]:
        with pytest.raises(error, match="dataset index 1"):
            grade_dataset(ds.add_column("rule", [None, value]), rubric_columns={name: "rule"})
    with pytest.raises(ValueError, match="dataset index 1: choose either"):
        grade_dataset(ds.add_column("policy", [None, "strict"]),
                      rubric_columns={"extraction": "policy", "completion": "mandatory"})


def test_typed_verdict_after_nulls_and_disk_round_trip(tmp_path):
    raw = datasets.Dataset.from_dict({
        "id": [10, 20, 30, 40], "key": ["1", "x+1", "1", "x/x"],
        "response": ["1", "x", "1+", "1"], "tags": [["a"], [], [], ["b", "c"]],
    })
    result = grade_dataset(raw, expected="key", actual="response", batch_size=1)
    result.save_to_disk(tmp_path / "graded")
    saved = datasets.load_from_disk(tmp_path / "graded")
    assert "verdict" not in raw.column_names
    assert saved.select_columns(raw.column_names)[:] == raw[:]
    grader = Verifier()
    rows = []
    for key, answer in zip(raw["key"], raw["response"]):
        verdict = grader.verify(key, answer)
        rows.append({k: getattr(verdict, k) for k in ("status", "equivalent", "message", "side", "offset", "witness")})
    assert list(saved["verdict"]) == rows
    assert rows[0]["side"] is None and rows[1]["witness"] and rows[2]["offset"] == 2
    assert rows[3]["side"] == "expected"


def test_disk_cache_respects_rubric_and_engine_version(tmp_path, monkeypatch):
    raw = datasets.Dataset.from_dict({"expected": ["1"], "actual": ["1.1"]})
    raw.save_to_disk(tmp_path / "inputs")
    source = datasets.load_from_disk(tmp_path / "inputs")
    first = grade_dataset(source)
    files = [Path(f["filename"]) for f in first.cache_files]
    assert len(files) == 1
    os.utime(files[0], (1_600_000_000, 1_600_000_000))
    second = grade_dataset(source)
    assert second.cache_files == first.cache_files and files[0].stat().st_mtime == 1_600_000_000
    assert second[0]["verdict"]["equivalent"] is False
    fresh = grade_dataset(source, cache_revision="review-2")
    assert fresh.cache_files != first.cache_files and fresh[:] == first[:]
    assert grade_dataset(source, cache_revision="review-2").cache_files == fresh.cache_files
    tolerance = grade_dataset(source, abs_tol="0.1")
    assert tolerance.cache_files != first.cache_files and tolerance[0]["verdict"]["equivalent"] is True
    monkeypatch.setattr("verimath.hf_datasets.version", lambda package: "next-engine")
    assert grade_dataset(source).cache_files != first.cache_files


def test_multiprocess_keeps_reordered_rows_and_format():
    source = datasets.Dataset.from_dict({"id": [7, 6, 5], "key": ["A", "B", "C"],
                                         "answer": ["A", "A", "C"]})
    view = source.select([2, 0, 1, 2]).with_format("arrow", columns=["id"])
    graded = grade_dataset(view, expected="key", actual="answer", column="grade",
                           choices="ABC", num_proc=2, workers=1, batch_size=1)
    assert graded.format["type"] == "arrow" and graded.format["columns"] == ["id", "grade"]
    rows = graded[:].to_pylist()
    assert [r["id"] for r in rows] == [5, 7, 6, 5]
    assert [r["grade"]["equivalent"] for r in rows] == [True, True, False, True]
    assert view.format["columns"] == ["id"]


def test_alternative_keys_keep_source_positions_and_arrow_types(tmp_path):
    raw = datasets.Dataset.from_dict({
        "id": [10, 20, 30, 40], "keys": [["0", "3"], ["0", "x<1"], ["3", "x/x"], ["2", "2"]],
        "answer": ["3", "1", "3", "2"],
    })
    raw.save_to_disk(tmp_path / "source")
    view = datasets.load_from_disk(tmp_path / "source").select([2, 0, 3, 1, 0]).with_format("arrow", columns=["id"])
    options = dict(expected="keys", actual="answer", alternatives=True, column="grade", batch_size=1, num_proc=2)
    result = grade_dataset(view, **options)
    assert result.format["columns"] == ["id", "grade"]
    assert result.features["grade"]["reference_index"] == datasets.Value("int64")
    rows = result[:].to_pylist()
    assert [r["id"] for r in rows] == [30, 10, 40, 20, 10]
    assert [(r["grade"]["reference_index"], r["grade"]["status"]) for r in rows] == [
        (2, "unsupported_expression"), (2, "equivalent"), (1, "equivalent"),
        (2, "inconclusive"), (2, "equivalent")]
    assert rows[0]["grade"]["side"] == "expected" and rows[0]["grade"]["offset"] == 1
    assert grade_dataset(view, **options).cache_files == result.cache_files
    result.save_to_disk(tmp_path / "graded")
    assert datasets.load_from_disk(tmp_path / "graded")[:].to_pylist() == rows


def test_alternatives_require_explicit_lists_and_report_the_source_row():
    for bad, error, reason in [([], ValueError, "1 to 64"), (["1"] * 65, ValueError, "1 to 64"),
                               ([None], TypeError, "reference 1"), (None, TypeError, "list or tuple")]:
        raw = datasets.Dataset.from_dict({"expected": [["1"], bad], "actual": ["1", "2"]})
        with pytest.raises(error, match=f"dataset index 1: .*{reason}"):
            grade_dataset(raw, alternatives=True, batch_size=1)
    raw = datasets.Dataset.from_dict({"expected": [["1"]], "actual": ["1"]})
    with pytest.raises(TypeError, match="index 0 must be text"):
        grade_dataset(raw)
    with pytest.raises(TypeError, match="alternatives must be a boolean"):
        grade_dataset(raw, alternatives="false")
    blank = grade_dataset(raw.select([]), alternatives=True)
    assert blank.features["verdict"]["reference_index"] == datasets.Value("int64") and len(blank) == 0


def _grade_shared_input(path, barrier, index):
    source = datasets.load_from_disk(path / "source")
    try:
        barrier.wait(timeout=45)
        result = grade_dataset(source)
        assert all(row["equivalent"] is True for row in result["verdict"])
        cache = Path(result.cache_files[0]["filename"])
        (path / f"reader-{index}").write_text(f"{cache.name} {cache.stat().st_mtime_ns}")
        barrier.wait(timeout=45)  # Keep both Arrow mappings open.
    except BaseException:
        barrier.abort()
        raise


def test_concurrent_processes_share_a_complete_cache(tmp_path):
    data = datasets.Dataset.from_dict({"expected": ["3"] * 20000, "actual": ["1+2"] * 20000})
    data.save_to_disk(tmp_path / "source")
    ctx = multiprocessing.get_context("spawn")
    barrier = ctx.Barrier(2)
    jobs = [ctx.Process(target=_grade_shared_input, args=(tmp_path, barrier, i)) for i in range(2)]
    for job in jobs:
        job.start()
    try:
        for job in jobs:
            job.join(timeout=75)
        assert [job.exitcode for job in jobs] == [0, 0]
    finally:
        for job in jobs:
            if job.is_alive():
                job.terminate()
                job.join()
    assert (tmp_path / "reader-0").read_text() == (tmp_path / "reader-1").read_text()


def test_empty_and_invalid_inputs():
    raw = datasets.Dataset.from_dict({"expected": ["1", "2"], "actual": ["1", None]})
    empty = grade_dataset(raw.select([]))
    assert len(empty) == 0 and empty.features["verdict"]["equivalent"] == datasets.Value("bool")
    with pytest.raises(TypeError, match="actual operand at dataset index 1"):
        grade_dataset(raw, batch_size=1)
    with pytest.raises(ValueError, match="unused verdict column"):
        grade_dataset(raw, column="actual")
    with pytest.raises(ValueError, match="missing input column"):
        grade_dataset(raw, actual="missing")
    with pytest.raises(ValueError, match="batch_size"):
        grade_dataset(raw, batch_size=0)
    with pytest.raises(ValueError):
        grade_dataset(raw.select([]), choices="AA")
    limited = datasets.Dataset.from_dict({"expected": ["1", "1"], "actual": ["1" * 100, "1"]})
    grades = grade_dataset(limited, input_bytes=32, batch_size=1)["verdict"][:]
    assert [(r["status"], r["equivalent"]) for r in grades] == [
        ("resource_limit_exceeded", None), ("equivalent", True)]
