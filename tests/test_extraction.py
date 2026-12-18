"""Exercise extraction policy using the installed wheel and independently labelled responses."""
import json
from pathlib import Path
import subprocess
import sys

import pytest

from verimath import Verifier, verify
from verimath.trl import make_reward


FIXTURES = Path(__file__).resolve().parents[1] / "fixtures"
CASES = json.loads((FIXTURES / "completions.json").read_bytes()) + json.loads(
    (FIXTURES / "answer-headings.json").read_bytes()
)


@pytest.mark.parametrize("spacing", [r"\,", r"\:", r"\;", r"\!", r"\, \;\!"])
def test_spacing_before_a_box_preserves_the_operator_and_offset(spacing):
    grade = Verifier(unit="cm", completion=True, require_unit=True)
    for span in (r"\boxed{3}", r"$\boxed{3}$", r"\(\boxed{3}\)"):
        text = "解答\n" + r"2 \cdot" + spacing + " " + span + " cm."
        result = grade.verify("3", text)
        assert (result.status, result.side, result.offset) == (
            "inconclusive", "actual", text.encode().index(b"\\boxed"))
    assert grade.verify("6", r"Final answer: \(\boxed{(2\cdot3)}\) cm.").equivalent is True


@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_policies_across_scalar_prepared_batch_and_reward(mode):
    for alphabet in (None, "ABCD"):
        cases = [r for r in CASES if r.get("choices") == alphabet]
        pairs = [(r["expected"], r["actual"]) for r in cases]
        v = Verifier(extraction=mode, choices=alphabet)
        batch = v.verify_batch(pairs)
        scores = make_reward(choices=alphabet, extraction=mode)(
            [[{"role": "assistant", "content": actual}] for _, actual in pairs], [key for key, _ in pairs])
        for row, (key, actual), b, score in zip(cases, pairs, batch, scores, strict=True):
            for result in (v.verify(key, actual), v.prepare(key).verify(actual), b):
                assert result.equivalent is row[mode], row["id"]
            assert score == (None if row[mode] is None else float(row[mode])), row["id"]


def test_references_remain_strict_and_offsets_address_original_utf8():
    s = "数学\nFinal answer: 1+)"
    for mode in ("completion", "final_line"):
        v = Verifier(extraction=mode)
        result = v.verify("1", s)
        assert (result.status, result.side, result.offset) == ("parse_failure", "actual", s.encode().index(b")"))
        assert v.verify("Final answer: 1", "Final answer: 1").side == "expected"
    bold = "数学\n**Answer:** 1+)"
    failure = Verifier(completion=True).verify("1", bold)
    assert (failure.side, failure.offset) == ("actual", bold.encode().index(b")"))
    for source, marker in [("数学\n### Final Answer\n\\[\n1+)\n\\]", b")"),
                           ("数学\n~~~text\n## Answer: 3", b"~~~")]:
        result = Verifier(completion=True).verify("3", source)
        assert result.side == "actual" and result.offset == source.encode().index(marker)
    assert verify("3", "Final answer: 3").equivalent is None
    source = "<think>~~~</think>\r\n数学\r\n  ~~~~text\r\n~~~\r\nFinal answer: 3"
    for mode in ("completion", "final_line"):
        failure = Verifier(extraction=mode).verify("3", source)
        assert (failure.status, failure.side, failure.offset) == (
            "inconclusive", "actual", source.encode().index(b"~~~~text"))
    with pytest.raises(ValueError, match="extraction"):
        Verifier(extraction="unrecognized")
    with pytest.raises(ValueError, match="either"):
        Verifier(completion=False, extraction="final_line")
    v = Verifier(extraction="final_line", input_bytes=32)
    assert v.verify("3", "x"*33 + "\nFinal answer: 3").status == "resource_limit_exceeded"
    assert v.verify("3", "Final answer: 3").equivalent is True


def test_cli_and_mixed_jsonl_extraction(tmp_path):
    cmd = [sys.executable, "-I", "-m", "verimath"]
    text = "I considered " + r"\boxed{4}." + "\nFinal answer: 3"
    single = subprocess.run([*cmd, "--final-line", "3", text], cwd=tmp_path, capture_output=True, check=True)
    assert json.loads(single.stdout)["status"] == "equivalent"
    rows = [{"id": 1, "expected": "3", "actual": "3"},  # default flag requires marker
            {"id": 2, "expected": "3", "actual": "3", "extraction": "strict"},
            {"id": 3, "expected": "3", "actual": text, "extraction": "final_line"},
            {"id": 4, "expected": "3", "actual": "Final answer: 3", "completion": False, "extraction": "strict"},
            {"id": 5, "expected": "3", "actual": "3", "extraction": "unknown"},
            {"id": 6, "expected": "3", "actual": "Answer: 4", "completion": True}]
    p = subprocess.run([*cmd, "batch", "--final-line"], input="\n".join(map(json.dumps, rows)).encode(),
                       capture_output=True, cwd=tmp_path, timeout=15)
    out = list(map(json.loads, p.stdout.splitlines()))
    assert [r["id"] for r in out] == [r["id"] for r in rows]
    assert [r["result"]["status"] for r in out if "result" in r] == [
        "inconclusive", "equivalent", "equivalent", "not_equivalent"]
    assert [r["error"]["code"] for r in out if "error" in r] == ["invalid_record"]*2
    assert json.loads(p.stderr)["invalid_records"] == 2 and p.returncode == 2


def test_formatted_claim_after_a_connector_still_conflicts():
    for options, key, other in [({}, "3", "2"), ({"choices": "AB"}, "B", "A"),
                                ({}, "1, 2, 3", "2, 1, 3"), ({}, "a_n=n", "a_n=n+1")]:
        v = Verifier(completion=True, **options)
        final = rf"Final answer: \boxed{{{key}}}"
        assert v.verify(key, final).equivalent is True
        for start in ["Thus, **Answer**:", "HENCE, **Final answer:**",
                      "So, ### Correct answer:", "Therefore, **ANSWER:**",
                      "We computed 2. ### Final answer:", "π。Thus, **Answer:**"]:
            result = v.verify(key, f"{start} {other}.\n{final}")
            assert result.equivalent is None, start


def test_earliest_math_declaration_survives_long_derivations():
    grade = Verifier(completion=True)
    work = ("π。We expand w and W. 1:2.\n" * 40)
    final = r"Final answer: \boxed{3}"
    assert grade.verify("3", work + final).equivalent is True
    for heading in ["FiNaL:", "**AnSWER**:", "### Answer:", "Thus, **ANSWER:**"]:
        for sep in [" ", "\n", "\r\n\n"]:
            response = work + heading + sep + "4.\n" + work + final
            result = grade.verify("3", response)
            assert result.equivalent is None
            assert result.message == "multiple final answer declarations"


def test_math_history_keeps_mixed_case_and_multibyte_conflicts():
    grade = Verifier(completion=True)
    prefix = "计算结果。πwλ: 2 + 2 = 4.\n" * 20
    line = r"Final answer: \boxed{3}"
    assert grade.verify("3", prefix + line).equivalent is True
    for claim in ["fInAl: 4", "AnSwEr: 4", "## **FINAL ANSWER:** 4", "My answer is 4",
                  "Hence, the correct ANSWER is 4", "计算结果。**Answer:** 4", "FINAL:\n4"]:
        result = grade.verify("3", prefix + claim + "\n" + line)
        assert result.status == "inconclusive" and result.side == "actual"
        assert result.message == "multiple final answer declarations"


def test_period_inside_boxed_math_span_preserves_offsets_and_conflicts():
    grade = Verifier(completion=True)
    for opening, closing in [(r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")]:
        for n in (-15, 0, 7):
            answer = rf"\boxed{{\frac{{{2*n}}}{{2}}}}"
            head = "Calcul vérifié.\nFinal answer: " + opening + answer
            for gap in ("", " ", "\n", "\r\n"):
                punctuated = head + "." + gap + closing
                assert grade.verify(str(n), punctuated).equivalent is True
                assert grade.verify(str(n+1), punctuated).equivalent is False
                assert grade.verify(str(n), "Final answer: 4.\n"+punctuated).equivalent is None
        broken = "Résultat.\nFinal answer: " + opening + r"\boxed{1+)}." + closing
        result = grade.verify("1", broken)
        assert result.side == "actual"
        assert result.offset == broken.encode().index(b")")
