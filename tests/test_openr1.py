"""Exercise conversion, grading and failure recovery using the installed OpenR1 importer."""
import json
import subprocess
import sys

import pytest

pa = pytest.importorskip("pyarrow")
import pyarrow.parquet as pq
from verimath.openr1 import records


def question(key, options, answers, kind="MCQ"):
    return dict(uuid="repeated-id", problem=options, answer=key, generations=answers, question_type=kind)


def test_parquet_to_batch_and_review(tmp_path):
    options = "A triangle has these angles.\n(A) 30°\n(C) 50°\n(B) 40°\n(D) 60°"
    rows = [question(r"\text{B}", options, ["ignored", "Final answer: (B)"]),
            question("D", options, ["ignored", r"Final answer: \boxed{A}"]),
            question("2", options, ["ignored", "1+1"]),
            question("B", options, ["ignored", "B"], kind="proof")]
    rows[2]["uuid"] = None
    source = tmp_path / "exam papers.parquet"
    pq.write_table(pa.Table.from_pylist(rows), source, row_group_size=2)
    emitted = list(records(source, generation=1))
    assert [r.get("choices") for r in emitted] == ["ABCD", "ABCD", None, None]
    assert [(r["id"], r["expected"], r["actual"]) for r in emitted] == [
        (row["uuid"], row["answer"], row["generations"][1]) for row in rows]
    assert all(r["generation"] == 1 and r["completion"] is True for r in emitted)
    dest = tmp_path / "inputs.jsonl"
    cmd = [sys.executable, "-Im", "verimath.openr1", str(source), "--generation", "1"]
    subprocess.run([*cmd, "--output", str(dest)], cwd=tmp_path, capture_output=True, check=True)
    piped = subprocess.check_output([*cmd, "--limit", "2"], cwd=tmp_path)
    assert list(map(json.loads, piped.splitlines())) == emitted[:2]
    assert list(map(json.loads, dest.read_bytes().splitlines())) == emitted
    run = subprocess.run([sys.executable, "-Im", "verimath", "batch", "--review", str(dest)],
                         cwd=tmp_path, capture_output=True, check=True)
    assert [json.loads(line)["result"]["status"] for line in run.stdout.splitlines()] == [
        "equivalent", "not_equivalent", "equivalent", "unsupported_expression"]


def test_routing_uses_a_complete_list_and_a_single_key(tmp_path):
    lines = "Options\nA: one\nB: two\nC: three\nD: four"
    bold = " ".join(r"\textbf{(" + c + ")} answer" for c in "ABCDE")
    table = [
        (r"\mathrm{(E)}", bold, "ABCDE"), ("C", "I. Consider these facts.\n" + lines, "ABCD"),
        ("A", lines + "\nB: again", None), ("A", lines.replace("C: three", ""), None),
        ("A", lines + "\nE: five\nF: six\nG: seven", None),
        ("A", lines + "\n" + bold, None), ("A", lines.replace("D: four", "(D) four"), None),
        ("A and D", lines, None), (r"\text{Z}", lines, None), ("Option A", lines, None),
        ("B", "No markers", None),
    ]
    path = tmp_path / "marks.parquet"
    pq.write_table(pa.Table.from_pylist([question(k, p, ["A: 1\nB: 2\nC: 3\nD: 4"])
                                          for k, p, _ in table]), path)
    assert [r.get("choices") for r in records(path)] == [labels for _, _, labels in table]


def test_export_every_generation_and_locate_its_grade(tmp_path):
    options = "A: one\nB: two\nC: three\nD: four"
    rows = [question("A", options, ["A", "B"]), question("4", "", []),
            question("8", "", ["4+4"]), question("3", "", ["1", "3", "2+1"])]
    rows[2]["uuid"] = None
    path = tmp_path / "shard.parquet"
    pq.write_table(pa.Table.from_pylist(rows), path, row_group_size=1)
    emitted = list(records(path, generation=None))
    assert [(r["source_row"], r["generation"], r["actual"]) for r in emitted] == [
        (index, position, text) for index, row in enumerate(rows)
        for position, text in enumerate(row["generations"])]
    assert [r["id"] for r in emitted] == [rows[r["source_row"]]["uuid"] for r in emitted]
    assert [r.get("choices") for r in emitted] == ["ABCD", "ABCD", None, None, None, None]
    assert list(records(path, generation=None, limit=2)) == emitted[:2]
    cmd = [sys.executable, "-Im", "verimath.openr1", str(path), "--all-generations"]
    exported = subprocess.check_output(cmd, cwd=tmp_path)
    assert list(map(json.loads, exported.splitlines())) == emitted
    graded = subprocess.check_output([sys.executable, "-Im", "verimath", "batch"],
                                     input=exported, cwd=tmp_path)
    assert [(r["line"], r["result"]["status"]) for r in map(json.loads, graded.splitlines())] == [
        (1, "equivalent"), (2, "not_equivalent"), (3, "equivalent"), (4, "not_equivalent"),
        (5, "equivalent"), (6, "equivalent")]
    assert subprocess.run([*cmd, "--generation", "0"], capture_output=True).returncode == 2

    rows[-1]["generations"][2] = None
    pq.write_table(pa.Table.from_pylist(rows), path)
    dest = tmp_path / "retained.jsonl"
    dest.write_bytes(b"previous export\n")
    failure = subprocess.run([*cmd, "-o", str(dest)], capture_output=True)
    assert failure.returncode == 2 and b"source row 3: missing string at generations[2]" in failure.stderr
    assert dest.read_bytes() == b"previous export\n"


def test_failed_conversion_preserves_existing_output(tmp_path):
    src, out = tmp_path / "source.parquet", tmp_path / "out.jsonl"
    rows = [question("2", "Q?", ["1", "2"]), question("3", "Q?", ["3"])]
    pq.write_table(pa.Table.from_pylist(rows), src, row_group_size=1)
    cmd = [sys.executable, "-Im", "verimath.openr1", str(src), "-o"]
    out.write_bytes(b"keep\n")
    original = src.read_bytes()
    for dest, args, detail in [(out, ["--generation", "1"], "source row 1"),
                               (out, ["--limit", "-1"], "nonnegative"), (src, [], "different output")]:
        proc = subprocess.run([*cmd, str(dest), *args], cwd=tmp_path, capture_output=True)
        assert proc.returncode == 2 and not proc.stdout and detail in proc.stderr.decode()
        assert out.read_bytes() == b"keep\n" and src.read_bytes() == original
        assert set(tmp_path.iterdir()) == {src, out}
    assert list(records(src, limit=0)) == []
    pq.write_table(pa.table({"uuid":["u"]}), src)
    with pytest.raises(ValueError, match="missing columns"):
        list(records(src))
