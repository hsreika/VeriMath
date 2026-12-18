"""Source positions and the two inspection paths must agree with the grader."""
import json
import subprocess
import sys

from verimath import Verifier, verify


def test_offsets_with_original_delimiters_and_reasoning():
    v = Verifier(completion=True)
    cases = [
        (r"Do not submit $\boxed{3}$.", r"\boxed"),
        ("<think>数学</think>\n" + r"\boxed{1} or \boxed{3}", r"\boxed{3}"),
        ("Expected:\n" + r"\boxed{3} extra", "extra"),
        ("  <think>still reasoning", "<think>"),
        ("<think>one <think>two</think> 3", "<think>two"),
        ("  <think>α < β <think>unfinished", "<think>α"),
        ("題目 </think> later <think> 3", "<think>"),
        ("<think>x < 2</think> 3 </think> stray", "</think> stray"),
        ("Answer:\n" + r"$\boxed{3", r"\boxed"),
        ("題目\nFinal answer: 1/(2-2)", "/"),
        ("  " + r"\frac{3}{0}", r"\frac"),
        ("−1+2^2048", "^"),
        ("x*x = cbrt(3)", "="),
    ]
    for actual, mark in cases:
        result = v.verify("3", actual)
        assert result.side == "actual" and result.equivalent is None
        assert result.offset == actual.encode().index(mark.encode()), actual
    for stop in [". ", "! ", "?\t", ";\u2003", "。", "．", "！", "？", "；"]:
        text = f"あ １.５{stop}Answer: 2\nFinal answer: 3"
        assert v.verify("3", text).equivalent is None
    text = "<think>α < β < γ</think>\n計算 3.14\nFinal answer: 3"
    assert v.verify("3", text).equivalent is True
    assert v.verify("4", text).equivalent is False
    for grader, key in [(Verifier(), r"$\boxed{3}"), (Verifier(choices="AB"), r"\text{A")]:
        result = grader.verify(key, "3")
        assert result.side == "expected" and result.offset == 0
    assert Verifier(answer_type="interval").verify(r"x in [\sqrt{2}+\sqrt{3},4]", "x=2").offset == 6


def test_excerpts_unicode_clipping_and_missing_source():
    v = Verifier(completion=True)
    source = "<think>秘密</think>\r\n" + "全"*55 + "\t\x1b\u202e " + r"Do not submit \boxed{3}."
    result = v.verify("3", source)
    rendered = result.explain(actual=source)
    assert "秘密" not in rendered and "..." in rendered and "\x1b" not in rendered and "\u202e" not in rendered
    assert r"\t\u{1b}\u{202e}" in rendered
    head, where, excerpt, pointer = rendered.splitlines()
    assert head == "[inconclusive] boxed value is introduced as a qualified or rejected answer"
    assert where == f"  --> actual:2:{source.splitlines()[-1].index(chr(92))+1} (byte {result.offset})"
    left = excerpt.split(" | ", 1)[1].split("\\boxed", 1)[0]
    assert pointer.split(" | ", 1)[1] == " "*(len(left) + left.count("全")) + "^"
    assert result.explain().endswith(f"actual (byte {result.offset})")
    assert result.explain(expected="3", actual="x") == result.explain()
    assert result.explain(expected="\ud800", actual=source) == rendered
    assert verify("1", "\ud800").explain(actual="\ud800").endswith("--> actual")
    assert verify("1", "−1+").explain(actual="−1+").endswith("1 | −1+\n  |    ^")
    assert verify("1","1").explain() == "[equivalent] identical polynomial coefficients"
    assert "x = 0" in verify("x", "x+1").explain()
    assert len(v.verify("1", "1"*65537).explain(actual="1"*65537)) < 100


def test_inspect_row_shares_jsonl_options_and_bounds(tmp_path):
    cmd = [sys.executable, "-Im", "verimath"]
    def check(args, data=b""):
        return subprocess.run([*cmd, *args], input=data, capture_output=True, cwd=tmp_path, timeout=15)
    record = dict(id="review\t42", expected="B", actual="A", choices="AB")
    valid = json.dumps(record).encode()
    mixed = b"\xef\xbb\xbf" + valid + b"\r\n" + b"x"*1048590 + b"\n" + valid
    path = tmp_path/"input.jsonl"
    path.write_bytes(mixed)
    for n in (1,3):
        proc = check(["explain","--line",str(n),str(path)])
        assert proc.returncode == 1 and not proc.stderr
        assert proc.stdout.decode().splitlines() == [f'JSONL line {n} (id "review\\t42")', "[not_equivalent] different option labels"]
    proc = check(["explain","--line","2","-"], mixed)
    assert proc.returncode == 2 and b"record_too_large" in proc.stdout
    proc = check(["explain","--line","4",str(path)])
    assert proc.returncode == 2 and b"input has 3 lines" in proc.stderr
    for args in (["explain","--line","0"],["batch","--line","1"],["explain","3"]):
        proc = check(args)
        assert proc.returncode == 2 and proc.stderr
    proc = check(["explain","--line","1"], b'{"expected":false}')
    assert proc.returncode == 2 and b"invalid_record" in proc.stdout
    row = dict(expected="3", actual="work\nFinal answer: 1/0", extraction="final_line")
    result = check(["explain","--line","2"], b"ignored\n"+json.dumps(row).encode())
    single = check(["explain","--final-line",row["expected"],row["actual"]])
    assert result.returncode == single.returncode == 2
    assert result.stdout.decode().splitlines()[1:] == single.stdout.decode().splitlines()
    assert [1,2] == [json.loads(line)["line"] for line in check(["batch"], b"{}\n"+valid).stdout.splitlines()]


def test_inspection_finishes_while_producer_is_still_open():
    cmd = [sys.executable, "-Im", "verimath", "explain", "--line", "2"]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        proc.stdin.write(b"{}\n" + b'{"expected":"1/2","actual":".5"}\n')
        proc.stdin.flush()
        assert proc.wait(timeout=10) == 0
        assert b"equivalent" in proc.stdout.read()
    finally:
        proc.kill()
        proc.communicate()
