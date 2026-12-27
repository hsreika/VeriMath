"""Exercise both launchers from outside the source checkout after wheel installation."""
import json
from pathlib import Path
from queue import Queue
import shutil
import subprocess
import sys
import sysconfig
from threading import Thread

import pytest
from verimath import Verifier


@pytest.fixture(params=["module", "console"])
def command(request):
    if request.param == "module":
        return [sys.executable, "-I", "-m", "verimath"]
    # Resolve the script belonging to this interpreter, even when a standalone
    # cargo-installed verimath is also on PATH.
    exe = shutil.which("verimath", path=sysconfig.get_path("scripts"))
    assert exe is not None, "the Python package did not install a console script"
    return [exe]


@pytest.mark.parametrize("completion,expected,actual,code", [
    (False, "-1/2", "-0.5", 0),
    (False, "x!=0", r"(-\infty,0) \cup (0,\infty)", 0),
    (False, "1", "2", 1),
    (False, "1", "1+", 2),
    (True, "6", r"Final: $\boxed{2 \times 3}$.", 0),
    (True, "3", r"Final: $2 \times \boxed{3}$.", 2),
])
def test_installed_cli(command, tmp_path, completion, expected, actual, code):
    flags = ["--completion"] if completion else []
    out = subprocess.run([*command, *flags, expected, actual], cwd=tmp_path,
                         capture_output=True, text=True, timeout=30)
    assert (out.returncode, out.stderr) == (code, "")
    result = Verifier(completion=completion).verify(expected, actual)
    assert json.loads(out.stdout) == {
        key: getattr(result, key) for key in ("status", "message", "side", "offset", "witness")
    }


def test_cli_help_and_usage(command, tmp_path):
    help_text = subprocess.run([*command, "--help"], cwd=tmp_path, capture_output=True,
                               text=True, check=True, timeout=30)
    assert "--completion" in help_text.stdout
    assert "Example:" in help_text.stdout
    bad = subprocess.run([*command, "1"], cwd=tmp_path, capture_output=True, text=True, timeout=30)
    assert bad.returncode == 2 and bad.stdout == "" and "EXPECTED ACTUAL" in bad.stderr


def test_cli_named_variable(command, tmp_path):
    opts = ["--variable", "t", "--completion"]
    result = subprocess.run([*command, *opts, "t<=1", r"Final: \boxed{(0,1]}."],
                            capture_output=True, text=True, timeout=30, cwd=tmp_path)
    assert result.returncode == 1 and json.loads(result.stdout)["status"] == "not_equivalent"
    invalid = subprocess.run([*command, "--variable", "tt", "1", "1"], cwd=tmp_path,
                             capture_output=True, text=True, timeout=30)
    assert invalid.returncode == 2 and "variable" in invalid.stderr and not invalid.stdout


def test_cli_choice_mode(command, tmp_path):
    args = [*command, "--choices", "ABCD", "--completion", "B", "Final answer: C"]
    answer = subprocess.run(args, cwd=tmp_path, capture_output=True, text=True, timeout=30)
    assert answer.returncode == 1 and json.loads(answer.stdout)["message"] == "different option labels"


def test_batch_file_matches_python_policies(command, tmp_path):
    rows = [
        {"id": "fraction", "expected": "1/2", "actual": r"Final: \boxed{0.5}"},
        {"id": 2**64-1, "variable": "t", "expected": "t <= 1", "actual": "(0,1]"},
        {"id": -91, "choices": "ACD", "expected": "C", "actual": "Final answer: C"},
        {"id": "日本", "choices": "AB", "completion": False, "expected": "A", "actual": "Answer: A"},
        {"id": "parse", "expected": "1", "actual": "1+", "metadata": {"split": "test"}},
        {"id": "budget", "expected": "2", "actual": "2" * 65537},
        {"id": "both-invalid", "expected": "sin(2)", "actual": "2" * 65537},
    ]
    # More domains than the stream cache can hold, then revisit the first.
    rows.extend({"variable": c, "expected": c, "actual": c + "+1"} for c in "abcdefghijk")
    rows.append(rows[0])
    path = tmp_path / "model answers.jsonl"
    path.write_bytes(b"\xef\xbb\xbf" + b"\r\n".join(json.dumps(row).encode() for row in rows))
    p = subprocess.run([*command, "batch", "--completion", str(path)], cwd=tmp_path, capture_output=True,
                       timeout=30)
    outputs = [json.loads(line) for line in p.stdout.splitlines()]
    assert len(rows) == len(outputs)
    statuses = {}
    for n, (row, out) in enumerate(zip(rows, outputs), start=1):
        kwargs = {k: row[k] for k in ("variable", "choices") if k in row}
        v = Verifier(completion=row.get("completion", True), **kwargs)
        truth = v.verify(row["expected"], row["actual"])
        assert out["line"] == n and out.get("id") == row.get("id")
        assert out["result"] == {k: getattr(truth, k) for k in ("status", "message", "side", "offset", "witness")}
        statuses[truth.status] = statuses.get(truth.status, 0) + 1
    assert p.returncode == 2 and statuses["resource_limit_exceeded"] == 1
    assert json.loads(p.stderr) == {"rows": len(rows), "invalid_records": 0, "statuses": statuses}
    invalid = outputs[6]["result"]
    assert (invalid["status"], invalid["side"]) == ("unsupported_expression", "expected")


def test_batch_contract_and_quickstart(command, tmp_path):
    repo = Path(__file__).resolve().parents[1]
    cases = json.loads((repo / "fixtures/contract.json").read_text(encoding="utf8"))
    payload = "\n".join(json.dumps(case) for case in cases).encode()
    run = subprocess.run([*command, "batch"], cwd=tmp_path, input=payload, capture_output=True, timeout=30)
    # The labelled exponent-budget case is an operational failure for the run.
    assert run.returncode == 2 and json.loads(run.stderr)["invalid_records"] == 0
    assert [json.loads(s)["result"]["status"] for s in run.stdout.splitlines()] == [c["status"] for c in cases]
    demo = subprocess.run([*command, "batch", "--completion", str(repo / "examples/answers.jsonl")],
                          cwd=tmp_path, capture_output=True, check=True, timeout=15)
    assert [(r["id"], r["result"]["status"]) for r in map(json.loads, demo.stdout.splitlines())] == [
        ("fraction", "equivalent"), ("endpoint", "not_equivalent"), ("exam-17", "equivalent"),
        ("exam-18", "unsupported_expression")]


def test_alternative_keys_across_cli_commands(command, tmp_path):
    rows = [
        dict(expected=["0", "3"], actual="Notes\nFinal answer: 3", extraction="final_line", is_correct=True),
        dict(expected=["x<1", "x>2"], actual="x<=1", is_correct=False),
        dict(expected=["0", "x<1"], actual="3", is_correct=True),
        dict(expected=["3", "2 s"], actual="3", unit="cm", is_correct=True),
        dict(expected=["3", "2"], actual="2", is_correct=False),
        dict(expected=list(map(str, range(64))), actual="63", is_correct=True),
        dict(expected=["3"], actual="3", is_correct=True),
        dict(expected="3", actual="3", is_correct=True),
    ]
    rows.extend(dict(expected=k, actual="3", is_correct=False) for k in ([], ["3"]*65, ["3", 4]))
    payload = "\n".join(json.dumps(row) for row in rows).encode()
    def run(*args):
        return subprocess.run([*command, *args], cwd=tmp_path, input=payload, capture_output=True, timeout=30)
    one = run("batch", "--review")
    four = run("batch", "--review", "--workers", "4")
    assert (four.returncode, four.stdout, four.stderr) == (one.returncode, one.stdout, one.stderr)
    assert one.returncode == 2 and json.loads(one.stderr)["invalid_records"] == 3
    out = list(map(json.loads, one.stdout.splitlines()))
    assert [row["reference_index"] for row in out[:7]] == [2, 1, 2, 2, 2, 64, 1]
    assert "reference_index" not in out[7]
    assert [row["result"]["status"] for row in out[:5]] == [
        "equivalent", "not_equivalent", "inconclusive", "unsupported_expression", "equivalent"]
    assert all(row["error"]["code"] == "invalid_record" for row in out[8:])
    assert "reference 2" in out[-1]["error"]["message"]
    inspected = run("explain", "--line", "2")
    assert inspected.returncode == 1 and b"Reference 1 of 2" in inspected.stdout
    assert b"x = 1" in inspected.stdout
    bad_key = run("explain", "--line", "4")
    assert bad_key.returncode == 2 and b"Reference 2 of 2" in bad_key.stdout
    assert b"2 s" in bad_key.stdout and b"^" in bad_key.stdout
    audit = run("check-labels")
    assert audit.returncode == 2
    issues = list(map(json.loads, audit.stdout.splitlines()))
    assert [(r["finding"], r["reference_index"]) for r in issues[:3]] == [
        ("ungraded_correct", 2), ("invalid_reference", 2), ("false_accept", 2)]


def test_batch_recovers_from_invalid_rows_and_bounds_the_line(command, tmp_path):
    valid = b'{"expected":"1","actual":"1"}'
    exact = valid.ljust(1024 * 1024)
    lines = [b"", b'["1","1"]', b'{"expected":"A"}', b'{', b'{"expected":1,"actual":"1"}',
             b'{"expected":"A","actual":"B","id":false}', valid[:-1] + b',"meta":"\xff"}',
             valid[:-1] + b',"id":"bad config","choices":"AB","variable":"a"}',
             b"Z" * (3 * 1024 * 1024), exact, exact + b" ", valid]
    p = subprocess.run([*command, "batch", "-"], input=b"\n".join(lines), cwd=tmp_path,
                       capture_output=True, timeout=30)
    out = [json.loads(line) for line in p.stdout.splitlines()]
    assert [o["line"] for o in out] == list(range(1, len(lines)+1))
    assert [o["error"]["code"] for o in out[:8]] == ["invalid_record"] * 8
    assert out[7]["id"] == "bad config"
    assert out[8]["error"]["code"] == out[10]["error"]["code"] == "record_too_large"
    assert out[9]["result"]["status"] == out[-1]["result"]["status"] == "equivalent"
    assert p.returncode == 2
    assert json.loads(p.stderr) == {"rows": len(lines), "invalid_records": 10, "statuses": {"equivalent": 2}}


@pytest.mark.parametrize("args", [["batch"], ["batch", "--workers", "4"], ["check-labels"]])
def test_dataset_commands_stream_before_eof(command, tmp_path, args):
    proc = subprocess.Popen([*command, *args, "--choices", "AB"], cwd=tmp_path,
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        verdicts = Queue()

        def receive():
            for _ in range(3):
                verdicts.put(proc.stdout.readline())

        reader = Thread(target=receive, daemon=True)
        reader.start()
        mismatch = b'{"expected":"A","actual":"B","is_correct":true}\n'
        proc.stdin.write(mismatch)
        proc.stdin.flush()
        assert json.loads(verdicts.get(timeout=15))["result"]["status"] == "not_equivalent"
        proc.stdin.write(mismatch * 2 + b'{"expected":"A",')
        proc.stdin.flush()
        assert [json.loads(verdicts.get(timeout=15))["line"] for _ in range(2)] == [2, 3]
        reader.join(timeout=1)
        stdout, stderr = proc.communicate(b'"actual":"A or B","is_correct":false}\n', timeout=15)
        assert json.loads(stdout)["line"] == 4
        if args == ["check-labels"]:
            assert json.loads(stderr)["counts"] == {"false_reject": 3, "ungraded_incorrect": 1}
            assert proc.returncode == 1
        else:
            assert json.loads(stderr)["statuses"] == {"not_equivalent": 3, "unsupported_expression": 1}
            assert proc.returncode == 0
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.communicate()


def test_parallel_batch_preserves_physical_rows_and_review(command, tmp_path):
    plain = b'{"id":7,"expected":"1/2","actual":".5"}'
    choice = b'{"id":7,"choices":"AB","expected":"A","actual":"B"}'
    # Boundaries split an encoded row, a UTF-8 code point, and the oversized record.
    block = 512 * 1024
    prefix = b'\xef\xbb\xbf' + choice + b'\r\n' + plain + b'\n'
    start = b'{"id":"'
    wide = start + b'x' * (block - len(prefix) - len(start) - 1) + "π".encode() + b'","expected":"2","actual":"2"}'
    rows = [wide, plain[:-1] + b',"meta":"\xff"}', b'', b'X' * (1024 * 1024 + 1),
            plain.ljust(1024 * 1024), *([choice, plain] * 300), plain]
    path = tmp_path / "split.jsonl"
    path.write_bytes(prefix + b'\n'.join(rows))
    args = [*command, "batch", "--review"]
    serial = subprocess.run([*args, str(path)], capture_output=True, timeout=30, cwd=tmp_path)
    parallel = subprocess.run([*args, "--workers", "4", str(path)], capture_output=True, timeout=30, cwd=tmp_path)
    assert (serial.returncode, parallel.returncode) == (2, 2)
    assert (parallel.stdout, parallel.stderr) == (serial.stdout, serial.stderr)
    results = list(map(json.loads, parallel.stdout.splitlines()))
    assert [r["line"] for r in results] == list(range(1, len(rows) + 3))
    assert [r["error"]["code"] for r in results if "error" in r] == [
        "invalid_record", "invalid_record", "record_too_large"]
    summary = json.loads(parallel.stderr)
    mismatch = next(g for g in summary["review"] if g.get("status") == "not_equivalent")
    assert mismatch["count"] == 301 and mismatch["lines"] == [1, 8, 10]


def test_batch_usage_and_missing_input(command, tmp_path):
    def run(*args):
        return subprocess.run([*command, "batch", *args], cwd=tmp_path, input=b"", capture_output=True, timeout=15)
    help_out = run("--help")
    assert help_out.returncode == 0 and b"expected and actual" in help_out.stdout
    empty = run()
    assert (empty.returncode, empty.stdout, json.loads(empty.stderr)["rows"]) == (0, b"", 0)
    for args in [("--workers",), ("--workers", "0"), ("--workers", "17"), ("--workers", "x"),
                 ("--workers", "2", "--workers", "3"), ("missing.jsonl",), ("--choices", "AA"), ("--unknown",), ("one", "two")]:
        p = run(*args)
        assert p.returncode == 2 and not p.stdout and p.stderr


def test_review_groups_follow_physical_lines_and_preserve_verdicts(command, tmp_path):
    def pair(expected, actual):
        return json.dumps({"id": "duplicate", "expected": expected, "actual": actual}).encode()
    too_big = b"x" * (1024 * 1024 + 1)
    rows = [pair("2", "2"), pair("x", "tan(x)"), pair("tan(x)", "x"), pair("1", "2"),
            b"[]", pair("x", "tan(x)"), b'{"actual":"bad"}', too_big, pair("x", "tan(x)"),
            pair("x", "tan(x)"), pair("1", "2^10000"), pair("x", "x=1")]
    payload = b"\xef\xbb\xbf" + b"\r\n".join(rows)
    def run(*flags):
        return subprocess.run([*command, "batch", *flags, "-"], input=payload, cwd=tmp_path,
                              capture_output=True, timeout=30)
    plain, reviewed = run(), run("--review")
    summary = json.loads(reviewed.stderr)
    groups = summary.pop("review")
    assert reviewed.stdout == plain.stdout and reviewed.returncode == plain.returncode == 2
    assert summary == json.loads(plain.stderr)
    assert [(g["count"], g["lines"]) for g in groups] == [
        (4, [2, 6, 9]), (2, [5, 7]), (1, [3]), (1, [4]), (1, [8]), (1, [11]), (1, [12])]
    assert groups[0]["side"] == "actual" and groups[2]["side"] == "expected"
    assert groups[0]["message"] == groups[2]["message"]
    assert groups[1] == {"error": "invalid_record", "count": 2, "lines": [5, 7]}
    assert groups[4] == {"error": "record_too_large", "count": 1, "lines": [8]}
    assert (groups[3]["status"], groups[5]["status"], groups[6]["side"]) == (
        "not_equivalent", "resource_limit_exceeded", None)
    assert sum(g["count"] for g in groups) == len(rows) - summary["statuses"]["equivalent"]


def test_check_labels_matches_verdicts_and_keeps_physical_lines(command, tmp_path):
    rows = [
        {"expected": "1/2", "actual": "0.5", "is_correct": True},
        {"expected": "1/2", "actual": "2", "is_correct": False},
        {"expected": "1", "actual": "1.1", "abs_tol": "0.2", "is_correct": False},
        {"expected": "60", "actual": "6", "is_correct": True, "id": "population"},
        {"expected": "B", "actual": "B or C", "choices": "ABC", "is_correct": True},
        {"expected": "B", "actual": "B or C", "choices": "ABC", "is_correct": False},
    ]
    path = tmp_path / "--reviewed"
    path.write_bytes(b"\xef\xbb\xbf" + b"\r\n".join(json.dumps(r).encode() for r in rows))
    def run(subcommand, *args):
        return subprocess.run([*command, subcommand, *args, "--", path.name], cwd=tmp_path,
                              capture_output=True, timeout=30)
    check, batch = run("check-labels"), run("batch")
    assert (check.returncode, batch.returncode) == (1, 0)
    findings = list(map(json.loads, check.stdout.splitlines()))
    verdicts = list(map(json.loads, batch.stdout.splitlines()))
    assert [r["finding"] for r in findings] == [
        "false_accept", "false_reject", "ungraded_correct", "ungraded_incorrect"]
    assert [r["result"] for r in findings] == [r["result"] for r in verdicts[2:]]
    assert [r["line"] for r in findings] == [3, 4, 5, 6]
    assert [r["is_correct"] for r in findings] == [False, True, True, False]
    assert findings[1]["id"] == "population"
    assert json.loads(check.stderr) == {"rows": 6, "counts": {k: 1 for k in
        ["correct_accept", "correct_reject", "false_accept", "false_reject", "ungraded_correct", "ungraded_incorrect"]}}
    path.write_text('{"expected":"1","actual":"A: 1","is_correct":true}', encoding="utf-8")
    check = run("check-labels", "--gsm8k")
    assert check.returncode == 0 and not check.stdout
    assert json.loads(check.stderr) == {"rows": 1, "counts": {"correct_accept": 1}}


def test_check_labels_recovers_from_errors_and_requires_independent_booleans(command, tmp_path):
    key = b'{"id":"reviewed","expected":"1","actual":"1"'
    rows = [key + b'}', key + b',"is_correct":1}', key + b',"is_correct":null}',
            key + b',"is_correct":false,"is_correct":true}', b"x" * (1024 * 1024 + 1),
            b'{"expected":"1/0","actual":"0","is_correct":false}',
            b'{"expected":"0","actual":"2^999999","is_correct":true}',
            key + b',"is_correct":false}', key + b',"is_correct":true}']
    def run(data, cmd="check-labels"):
        return subprocess.run([*command, cmd, "-"], input=data, cwd=tmp_path, capture_output=True, timeout=30)
    checked = run(b"\n".join(rows))
    issues = [json.loads(line) for line in checked.stdout.splitlines()]
    assert checked.returncode == 2 and [r["line"] for r in issues] == list(range(1, 9))
    assert all(r["id"] == "reviewed" and "is_correct" not in r for r in issues[:4])
    assert issues[4]["error"]["code"] == "record_too_large"
    assert issues[5]["result"]["side"] == "expected" and issues[6]["result"]["status"] == "resource_limit_exceeded"
    assert json.loads(checked.stderr) == {"rows": 9, "counts": {"invalid_record": 5, "invalid_reference": 1,
        "execution_failure": 1, "false_accept": 1, "correct_accept": 1}}
    empty = run(b"")
    assert empty.returncode == 2 and not empty.stdout and json.loads(empty.stderr)["rows"] == 0
    # The ordinary batch format still ignores this metadata, even with non-boolean values.
    assert run(b"\n".join(rows[:4]), "batch").returncode == 0


def test_check_labels_audits_review_decisions(command, tmp_path):
    corpus = Path(__file__).resolve().parents[1] / "examples" / "grading-rubrics.jsonl"
    checked = subprocess.run([*command, "check-labels", corpus], cwd=tmp_path, capture_output=True)
    assert checked.returncode == 0 and checked.stdout == b""
    labels = [json.loads(line)["expected_decision"]
              for line in corpus.read_text(encoding="utf-8").splitlines()]
    assert set(labels) == {"equivalent", "not_equivalent", "review"}
    assert json.loads(checked.stderr) == {"rows": len(labels), "counts": {
        "correct_accept": labels.count("equivalent"),
        "correct_reject": labels.count("not_equivalent"),
        "correct_review": labels.count("review")}}

    rows = [{"expected": "1", "actual": v, "expected_decision": "review"}
            for v in ["1", "0", "1+", "2^999999"]]
    rows.append({"expected": "1/0", "actual": "1+", "expected_decision": "review"})
    rows.append({"expected": "1", "actual": "1", "is_correct": True})
    def run(records):
        return subprocess.run([*command, "check-labels", "-"], capture_output=True,
                              input=b"\n".join(json.dumps(r).encode() for r in records))
    disagreements = run(rows[:3])
    assert disagreements.returncode == 1
    errors = run(rows)
    assert errors.returncode == 2
    issues = list(map(json.loads, errors.stdout.splitlines()))
    assert [(r["line"], r["finding"]) for r in issues] == [
        (1, "unexpected_accept"), (2, "unexpected_reject"), (4, "execution_failure"), (5, "invalid_reference")]
    assert all(r["expected_decision"] == "review" and "is_correct" not in r for r in issues)
    assert json.loads(errors.stderr)["counts"]["correct_review"] == 1


def test_check_labels_rejects_malformed_decision_labels(command):
    fields = ['"expected_decision":"typo"', '"expected_decision":true', '"expected_decision":null',
              '"expected_decision":{"review":null}', '"expected_decision":"review","is_correct":false',
              '"expected_decision":null,"is_correct":true', '"is_correct":null,"expected_decision":"review"',
              '"expected_decision":"review","expected_decision":"review"', '"is_correct":"review"']
    data = "\n".join('{"id":"item","expected":"1","actual":"1",' + f + "}" for f in fields).encode()
    checked = subprocess.run([*command, "check-labels", "-"], input=data, capture_output=True)
    assert checked.returncode == 2
    assert json.loads(checked.stderr) == {"rows": len(fields), "counts": {"invalid_record": len(fields)}}
    assert all(r["id"] == "item" and "expected_decision" not in r and "is_correct" not in r
               for r in map(json.loads, checked.stdout.splitlines()))
    batch = subprocess.run([*command, "batch", "-"], input=data, capture_output=True)
    assert batch.returncode == 0 and len(batch.stdout.splitlines()) == len(fields)


def test_review_accepts_empty_runs_and_respects_end_of_options(command, tmp_path):
    only_match = tmp_path / "--review"
    only_match.write_bytes(b'{"expected":"1","actual":"1"}\n')
    for args in (["batch", "--review"], ["batch", "--review", "--", "--review"]):
        result = subprocess.run([*command, *args], cwd=tmp_path, input=b"", capture_output=True)
        assert result.returncode == 0 and json.loads(result.stderr)["review"] == []
    for args in (["--review", "1", "1"], ["explain", "--review", "1", "1"],
                 ["batch", "--review", "--review"], ["batch", "--review", "--line", "1"]):
        result = subprocess.run([*command, *args], cwd=tmp_path, input=b"", capture_output=True)
        assert result.returncode == 2 and not result.stdout

def test_boxed_operands_and_explicit_results():
    corpus = Path(__file__).resolve().parents[1] / "examples" / "boxed-operands.jsonl"
    run = subprocess.run([sys.executable, "-m", "verimath", "check-labels", str(corpus)],
                         capture_output=True, check=True)
    assert json.loads(run.stderr) == {"rows": 68, "counts": {
        "correct_accept": 24, "correct_reject": 5, "correct_review": 39}}
