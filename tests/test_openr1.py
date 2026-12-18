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


def test_question_types_are_opt_in_and_shared_by_every_generation(tmp_path):
    path = tmp_path / "shapes.parquet"
    prompts = ["P is the midpoint of A and B. Find the coordinates of point P.",
               "Solve 1<x<2. Give your answer in interval notation.",
               "What is the answer?"]
    submissions = [r"The ordered pair is \boxed{(1,2)}.", r"The interval is \boxed{(1,2)}."]
    data = [question("(1,2)", p, submissions, "math-word-problem") for p in prompts]
    pq.write_table(pa.Table.from_pylist(data), path)
    plain = list(records(path, generation=None))
    assert all("answer_type" not in row and "rubric_source" not in row for row in plain)
    emitted = list(records(path, generation=None, infer_answer_type=True))
    assert [row.get("answer_type") for row in emitted] == ["tuple"]*2 + ["interval"]*2 + [None]*2
    assert all(row["rubric_source"] == "question" for row in emitted[:4])
    assert emitted[4:] == plain[4:]
    command = [sys.executable, "-Im", "verimath.openr1", str(path),
               "--all-generations", "--infer-answer-type"]
    exported = subprocess.check_output(command, cwd=tmp_path)
    assert list(map(json.loads, exported.splitlines())) == emitted
    batch = tmp_path / "inferred.jsonl"
    batch.write_bytes(exported)
    result = subprocess.check_output([sys.executable, "-Im", "verimath", "batch", str(batch)],
                                     cwd=tmp_path)
    assert [json.loads(line)["result"]["status"] for line in result.splitlines()] == [
        "equivalent", "inconclusive", "inconclusive", "equivalent",
        "unsupported_expression", "unsupported_expression"]
    with pytest.raises(ValueError, match="either"):
        list(records(path, rubric_columns={"answer_type": "kind"}, infer_answer_type=True))
    with pytest.raises(TypeError, match="bool"):
        list(records(path, infer_answer_type="yes"))


def test_question_inference_does_not_guess_from_incidental_terms_or_bad_keys(tmp_path):
    rows = [
        ("(2,1)", "A point belongs to the interval (0,3). What is the answer?"),
        ("(0,2)", "Prove the first claim. Find the coordinates of point P."),
        ("(0,2)", "(I) Find the slope. (II) Give your answer as an ordered pair."),
        ("(0,2)", "Do not give an interval. Give your answer as an ordered pair."),
        ("(0,2)", "Use polar coordinates. Find the coordinates of point P."),
        ("(0,2)", "Write the answer as an interval or set."),
        ("(0,2,3)", "Give your answer in interval notation."),
        ("(0,2,3)", "Give your answer as an ordered pair."),
        ("(0,2)", "Give your answer as an ordered triple."),
        ("[0,2]", "Find the coordinates of point P."),
    ]
    path = tmp_path / "abstain.parquet"
    data = [question(k, p, [r"The interval is \boxed{(0,2)}."], "math-word-problem") for k,p in rows]
    data += [question("(0,2)", "Find the coordinates of point P.", ["(0,2)"], kind)
             for kind in ("proof", "MCQ", "other")]
    pq.write_table(pa.Table.from_pylist(data), path)
    assert list(records(path, infer_answer_type=True)) == list(records(path))


def test_explicit_author_rubrics_are_separate_from_prompt_inference(tmp_path):
    path = tmp_path / "authored.parquet"
    prompt = "Pick one.\nA: first\nB: second\nC: third\nD: fourth"
    fields = {"answer_type": "kind", "variables": "names", "choices": "labels", "assignments": "fields",
              "unit": "measure", "require_unit": "required", "abs_tol": "tolerance", "variable": "symbol"}
    cases = [
        ("(0,1)", ["(0,1)", "(1,0)"], {"kind": "tuple"}),
        ("(0,1)", ["0<x<1", "[0,1]"], {"kind": "interval"}),
        ("x+y=2", ["2y=4-2x", "x=y"], {"names": "x,y"}),
        ("A", ["A", "D"], {"labels": "ABCD"}),
        ("x=2,y=3", ["y=3,x=2", "x=2"], {"fields": "x,y"}),
        ("2", ["201 cm", "2"], {"measure": "m", "required": True, "tolerance": "0.02"}),
        ("t+t", ["2t", "2x"], {"symbol": "t"}),
    ]
    rows = [{**question(k, prompt, responses), **dict.fromkeys(fields.values()), **rubric}
            for k, responses, rubric in cases]
    pq.write_table(pa.Table.from_pylist(rows), path)
    data = list(records(path, generation=None, rubric_columns=fields))
    assert all(row["rubric_source"] == "author" and row["source_row"] == i//2 for i, row in enumerate(data))
    assert "rubric_source" not in next(records(path))
    assert "answer_type" not in next(records(path))
    command = [sys.executable, "-Im", "verimath", "batch", "--review"]
    result = subprocess.check_output(command, input=b"".join(json.dumps(r).encode()+b"\n" for r in data))
    statuses = [json.loads(line)["result"]["status"] for line in result.splitlines()]
    assert statuses == ["equivalent", "not_equivalent"] * 4 + [
        "equivalent", "inconclusive", "equivalent", "inconclusive", "equivalent", "unsupported_expression",
    ]


def test_author_rubric_errors_do_not_fall_back_to_inference(tmp_path):
    path = tmp_path / "bad.parquet"
    row = question("A", "Choose.\nA: one\nB: two\nC: three\nD: four", ["A"])
    pq.write_table(pa.Table.from_pylist([{**row, "kind": None, "bad": 2, "correctness_math_verify": "A",
                                         "labels": "ABCD", "units": "m", "extra": "x"*257}]), path)
    assert next(records(path))["choices"] == "ABCD"
    for mapping in [{}, {"choices": "answer"}, {"variable": "generations"}, {"choices": "correctness_math_verify"},
                    {"answer_type": "kind"}, {"unit": "units", "choices": "labels"}, {"variable": "extra"},
                    {"completion": "kind"}, {"variable": "missing"}, {"work": "bad"}]:
        with pytest.raises(ValueError):
            list(records(path, rubric_columns=mapping))
    with pytest.raises(TypeError, match="dataset index 0"):
        list(records(path, rubric_columns={"choices": "bad"}))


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
