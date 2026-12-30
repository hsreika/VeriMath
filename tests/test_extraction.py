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


def test_tentative_introductions_survive_connectors_and_terminal_headings():
    grade = Verifier(completion=True)
    for intro in [
        "I guess it is", "I GUESS that the final answer is", "It may be",
        "My best guess would be", "I am not sure that the correct answer is",
        "My tentative solution is", "It is probably", "I suspect that it is",
        "Not the final answer:", "This would not be the correct solution:",
        "I am guessing the answer is", "I am unsure whether it is",
        "I guess it is,", "Do not give the final answer as", "Approximate final answer:",
        "I am unsure if it is", "I am not convinced it is", "An example of a wrong solution is",
    ]:
        text = "前文。\n" + intro + r" \(\boxed{2}\)."
        for key in ("2", "3"):
            result = grade.verify(key, text)
            assert (result.status, result.side) == ("inconclusive", "actual"), intro
            assert result.offset == len(text.split(r"\boxed")[0].encode())
    for intro in [
        "That guess was incorrect. The final answer is",
        "The number of terms not divisible by three is",
        "The correct answer is", "<think>I guess it is 3.</think>It is",
        "Option D is incorrect\n\n**Final Answer:**",
        "Because the first claim is false, the correct answer is",
        "The number of different possible values it may take is",
        "The number Anton guessed is", "The volume of the cone about it is",
    ]:
        text = intro + r" \boxed{2}."
        assert grade.verify("2", text).equivalent is True, intro
        assert grade.verify("3", text).equivalent is False, intro


def test_repeated_exact_constants_keep_the_original_claim_and_all_guards():
    grade = Verifier(completion=True)
    box = r"\boxed{2\sqrt{3}}"
    first = rf"The area of \(\triangle PQR\) is \({box}\)."
    echo = "\n\n" + rf"\[{box}\]"
    template = "Please write your final answer in \\boxed{}.\n"
    for text in [first + echo, template + first]:
        assert grade.verify(r"\sqrt{12}", text).equivalent is True
        assert grade.verify("2", text).equivalent is False
        for bad in ["The second answer", "The replacement", "The wrong area",
                    r"The value of $x", r"The area of \((x\)"]:
            assert grade.verify(r"\sqrt{12}", text.replace(r"The area of \(\triangle PQR\)", bad)).equivalent is None
    for changed in [r"\boxed{\sqrt{12}}", r"\boxed{2\sqrt{2}}", box + " cm", "2*" + box]:
        assert grade.verify(r"\sqrt{12}", first + echo.replace(box, changed)).equivalent is None
    assert grade.verify(r"\sqrt{12}", template + first + echo).equivalent is None
    assert grade.verify(r"\sqrt{12}", first + "\n(ii) " + box).equivalent is None


def test_empty_box_instruction_can_precede_a_numbered_fill_in():
    grade = Verifier(completion=True)
    prefix = r"Please put your final answer in \boxed{}:" + "\n"
    task = r"3. If \(x=4\), then the value of \(2x\) is \(\qquad\)"
    end = "\n" + r"Thus, the value of \(2x\) is \(\boxed{8}\)."
    for question in [task, task.removesuffix(r" \(\qquad\)"), task.replace("If", "Given")]:
        assert grade.verify("8", prefix + question + end).equivalent is True
        assert grade.verify("9", prefix + question + end).equivalent is False
    for bad in [task.replace("If", "Only if"), task.replace("then", "submit"),
                task.replace("If", "If this is an example and"),
                task.replace(r"\qquad", "7"), task.replace("then", "then if true,"),
                task.replace("x=4", "2x=7"), task + "\nIf true:", task + "\n" + task,
                task + "\nThe answer is 7.", task + "\nPart II:", task + " unless x=0."]:
        assert grade.verify("8", prefix + bad + end).equivalent is None, bad
    assert grade.verify("8", prefix.replace("{}", "{8}") + task + end).equivalent is None
    assert grade.verify("8", prefix + task.replace("2x", "3x") + end).equivalent is None
    assert grade.verify("8", prefix + task.replace("x=4", "2x=7") + "\n" + r"Answer: \boxed{8}").equivalent is None
    assert grade.verify("8", prefix + task + end + " cm.").equivalent is None


def test_empty_box_instruction_never_consumes_an_answer():
    grade = Verifier(completion=True)
    result = r"Thus, the result is \(\boxed{12}\)."
    prompt = r"Please write your final answer inside \boxed{}:" + "\n"
    for lead in [prompt, "Put your answer in \\boxed{}.\r\n",
                 "Work step by step and place your answer within \\boxed{}\n",
                 "<think>a hidden \\boxed{9}</think>\n" + prompt]:
        assert grade.verify("12", lead + result).equivalent is True
        assert grade.verify("13", lead + result).equivalent is False
        assert grade.verify("1/3", lead + r"Final answer: \boxed{\frac{1}{3}}").equivalent is True
        assert Verifier().verify("12", lead + result).equivalent is None
    for invalid in ["", "Earlier: 12.\n", "Do not ", "Example: ", "If possible, "]:
        text = invalid + prompt + result if invalid else prompt.replace("{}", "{12}") + result
        assert grade.verify("12", text).equivalent is None
    for question in ["Question 8, Compute six plus six.", "【Question 8】Compute six plus six."]:
        assert grade.verify("12", prompt + question + "\n" + result).equivalent is True
        assert grade.verify("12", prompt + question + "\n" + question + "\n" + result).equivalent is None
    for prior in ["Answer: 7.", "Actually, the answer is 7.", "(ii) Work.", "Part B.",
                  "Problem 2.", "Question 3.", "This is incomplete.", "This attempt is mistaken.",
                  "Revoke this solution.", "I am unconvinced.", "This is misleading.",
                  "I got 17.", "I withdraw this.",
                  "My selection is 7.", "The solution equals 17.", "I abandon this.",
                  "My choice was 7.", "Below is a draft.", "Skip this solution.",
                  r"The value of \(x\) is \(3\).", "The angle in degrees.", "1. First.",
                  "Do not submit this.", "Assume it holds.", "If x is positive.",
                  "I am unsure.", "The result is 7.", "An example.", r"\boxed{12}"]:
        assert grade.verify("12", prompt + prior + "\n" + result).equivalent is None
    for bad in [r"\boxed{12}", prompt + result, r"Final answer: 2 \times \boxed{12}",
                r"\[x=3\]" + "\n" + r"The value of \(x\) is \boxed{12}.",
                result + " unless x=0", result + r" or \boxed{9}", result + " cm",
                result.replace("12", "12} + 1{"), result.replace("12", "x")]:
        assert grade.verify("12", prompt + bad).equivalent is None
    text = prompt + "解答.\n" + result
    error = Verifier(completion=True, bits=2).verify("1", text)
    assert (error.status, error.side, error.offset) == (
        "resource_limit_exceeded", "actual", text.encode().rindex(b"12"))
    for limit in [dict(input_bytes=32), dict(work=10)]:
        z = Verifier(completion=True, **limit).verify("1", text)
        assert (z.status, z.side) == ("resource_limit_exceeded", "actual")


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


@pytest.mark.parametrize("other", [
    r"\boxed {A}", "\\boxed\t{4}", "\\boxed\n{3}", "\\boxed\u2009{1}",
    r"\boxed A", r"\fbox{3}", r"\framebox[2em]{A}",
])
def test_a_second_box_cannot_hide_behind_spacing_or_an_alternative_command(other):
    prefix = "<think>hidden</think>\nπ verified.\n"
    for choices, key in [(None, "3"), ("ABC", "B")]:
        grade = Verifier(completion=True, choices=choices)
        for last in [key, rf"\boxed{{{key}}}"]:
            text = prefix + other + "\nThe answer is " + last
            result = grade.verify(key, text)
            assert (result.status, result.side) == ("inconclusive", "actual")
            assert result.offset == len(prefix.encode())
            assert "box" in result.message
        box = rf"\boxed{{{key}}}"
        assert grade.verify(key, "<think>" + other + "</think>\n" + box).equivalent is True
        assert grade.verify(key, "Three boxes.\nThe answer is " + box).equivalent is True
    marked = Verifier(extraction="final_line")
    assert marked.verify("3", other + "\nFinal answer: 3").equivalent is True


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


def test_complete_boxed_calculations_compare_every_step_before_grading():
    grade = Verifier(completion=True)
    for opening, closing in [(r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")]:
        for n in range(-5, 7):
            shown = rf"({n})/2 = \frac{{{3*n}}}{{6}} = \boxed{{{n}/2}}"
            actual = "**Final Answer:**\n" + opening + shown + "." + closing
            assert grade.verify(f"{n}/2", actual).equivalent is True
            assert grade.prepare(f"{n+2}/2").verify(actual).equivalent is False
            for bad in [shown.replace(f"({n})", f"({n+1})"), shown.replace("{6}", "{0}")]:
                assert grade.verify(f"{n}/2", opening + bad + closing).equivalent is None

    for display in [r"\[2\sqrt{3}=\sqrt{12}\]", r"$$2\sqrt{3}=\sqrt{12}$$"]:
        actual = display + "\n" + r"\boxed{\sqrt{12}}"
        assert grade.verify(r"2\sqrt{3}", actual).equivalent is True
        assert grade.verify("3", actual).equivalent is False
        assert grade.verify("3", display + "\n" + r"\boxed{3}").equivalent is None


def test_boxed_calculations_require_one_unconditional_numeric_record():
    grade = Verifier(completion=True)
    final = r"\[10+1=\boxed{11}\]"
    assert verify("11", final).equivalent is None
    assert grade.verify("11", "Final answer: " + final).equivalent is True
    for intro in ["Answer: 12.", "Example:", "Only if x=3.", r"\boxed{11}", "I got 11."]:
        assert grade.verify("11", intro + "\nFinal answer: " + final).equivalent is None
    for expression in [
        "11=7", "0/(2-2)+11", "0*x+11", "x=11", "1+10%", "11 kg", "1,11",
        r"\sqrt{121}\pm0", "11^0+10=0^0+10", "3*3+2=" + "11=" * 8 + "11",
    ]:
        assert grade.verify("11", rf"\[{expression}=\boxed{{11}}\]").equivalent is None
    for actual in [r"\[11\]\boxed{11}", r"\(11=\boxed{11}\]", r"$11=2\boxed{11}$",
                   r"\[10+1=\boxed{11}\] kg", r"\[10+1=\boxed{11}+1\]"]:
        assert grade.verify("11", actual).equivalent is None
    # Numeric evidence cannot rely on the formal polynomial empty product.
    assert verify("1", "0^0").equivalent is True
    for base in ["0", "(1-1)", r"(\sqrt{2}-\sqrt{2})", r"(0\pi)"]:
        assert grade.verify("1", rf"\[{base}^0=\boxed{{1}}\]").equivalent is None


def test_boxed_calculations_preserve_offsets_and_share_the_budget():
    actual = "<think>π</think>\n" + r"Final: \(1+1=17=\boxed{2}\)"
    result = Verifier(completion=True).verify("2", actual)
    assert result.status == "inconclusive" and result.side == "actual"
    assert result.offset == actual.encode().index(b"17")
    good = r"\[1+1=2=\boxed{2}\]"
    assert Verifier(completion=True, tokens=7).verify("2", good).equivalent is True
    for limit in [dict(tokens=6), dict(work=26), dict(depth=1)]:
        text = good if "depth" not in limit else r"\[((1))+1=\boxed{2}\]"
        failure = Verifier(completion=True, **limit).verify("2", text)
        assert failure.status == "resource_limit_exceeded" and failure.side == "actual"


def test_scalar_results_must_agree_before_key_comparison():
    grade = Verifier(completion=True)
    for heading in ("Result:", "The calculated result is", "**Final result:**",
                    "The exact result is", "The result is", "RESULT:"):
        for n in (-8, 0, 5):
            value = rf"\frac{{{2*n}}}{{4}}"
            final = "\n" + rf"Final answer: \boxed{{{n}/2}}"
            for claim in [heading + " " + value, heading + "\n" + rf"\[{value}\]",
                          heading + " " + value + f". The final result is {n}/2."]:
                assert grade.verify(f"{n}/2", claim + final).equivalent is True
                assert grade.verify(f"{n+1}/2", claim + final).equivalent is False
                conflict = claim.replace(value, f"{n+1}/2") + final
                for key in (f"{n}/2", f"{n+1}/2", "17"):
                    assert grade.prepare(key).verify(conflict).equivalent is None

    final = "\n" + r"Final answer: \boxed{2(\sqrt{4})}"
    for record in [r"\[5\]", "$5$", "\\[\n5\n\\]", "5.", "The result is 5.",
                   "Result: 0^0+3", "Result: 4+1/0", "Result: 4 or 5",
                   "Result: x", "Result: 4%", "Result: 4 = 3+2", "Result: 4 kg",
                   "Result: 3; the final result is 4", r"\[5\]" + "\n" + r"\[4\]"]:
        assert grade.verify("4", record + final).equivalent is None, record
    assert grade.verify("4", "Result: 4! / 3! = 4" + final).equivalent is True
    assert grade.verify("4", "Result: 3! = 4" + final).equivalent is None
    assert grade.verify("4", "Result: 3!=4" + final).equivalent is None
    assert grade.verify("4", r"\[2+2=4\]" + final).equivalent is True
    assert grade.verify("0", r"\[\pi\]" + "\nResult:\n" + r"\boxed{\pi}").equivalent is False


def test_scalar_review_offsets_and_shared_limits():
    grade = Verifier(completion=True)
    final = "\n" + r"Final answer: \boxed{4}"
    for intro in ("", "π café. ", "<think>Result: 4 🙃</think>\n"):
        actual = intro + "Result: 17" + final
        r = grade.verify("4", actual)
        assert (r.status, r.side, r.offset) == ("inconclusive", "actual", actual.encode().index(b"17"))
    for claim in ("**Result**: 17", "The final result is 17", "Result:\n" + r"\[17\]"):
        assert grade.verify("4", "Earlier work.\n" + claim + final).equivalent is None
    assert grade.verify("4", "<think>Result: 17</think>" + final).equivalent is True
    assert grade.verify("4", "Result: 4\n" * 8 + final).equivalent is True
    assert grade.verify("4", "Result: 4\n" * 9 + final).equivalent is None
    actual = "Result: 2+2" + final
    assert Verifier(completion=True, tokens=5).verify("4", actual).equivalent is True
    for limits in ({"tokens": 4}, {"work": 36}):
        assert Verifier(completion=True, **limits).verify("4", actual).status == "resource_limit_exceeded"


def test_scalar_records_do_not_assign_a_role_to_intermediate_work():
    grade = Verifier(completion=True)
    for work in [r"Compute the square." + "\n" + r"\[4^2=16\]",
                 "Compute the probability. The result is " + r"\(\frac{1}{3}\).",
                 "Calculate the first term. Result: 10.\nSubtract the second term.",
                 "2. **Result**:\n   The last container holds four liters.",
                 r"\[x=17\]", "Consider a separate quantity.\n17"]:
        assert grade.verify("4", work + "\n" + r"Final answer: \boxed{4}").equivalent is True, work
    totals = "Running totals.\n" + "\n".join(rf"\[{n}+1={n+1}\]" for n in range(15))
    assert grade.verify("15", totals + "\n" + r"Final answer: \boxed{15}").equivalent is True


def test_explicit_final_scalar_keeps_its_scope_across_intervening_prose():
    grade = Verifier(completion=True)
    for label in ("Final result:", "**Final result**:", "**The final result is**",
                  "### Final result:", "## **Final result:**", "Hence, final result:"):
        start = "Check the sum.\n" + label + " "
        box = "\n" + r"Final answer: \boxed{2}"
        assert grade.verify("2", start + "4/2" + box).equivalent is True
        for body in ["3", "3 kg", "3 + x", r"\ln(3)", "2/0", r"\[1+2\]"]:
            for intervening in ("", "\nWe are done.", ". We are done.", "; so we finish.",
                                "\nThe result is 2", "\n2"):
                assert grade.verify("2", start + body + intervening + box).equivalent is None
        for suffix in ("The total is", r"The value of \(x\) is", "Here goes:"):
            assert grade.verify("2", start + "3\n" + suffix + r" \boxed{2}").equivalent is None

    steps = "Work backwards.\n1. Final result: 3\n2. Subtract one to recover the input."
    assert grade.verify("2", steps + "\n" + r"The original number is \boxed{2}.").equivalent is True
    for work in ("Section 3.\n### Final result\n- Four lengths were added.",
                 "Known quantities.\nThe final result is approximately 2.9.",
                 "Calculate both coordinates.\nThe final result is " + r"\(x=3\)."):
        assert grade.verify("2", work + "\n" + r"Final answer: \boxed{2}").equivalent is True


@pytest.mark.parametrize("extraction", ["completion", "final_line"])
def test_solved_pairs_and_exclusions_are_not_discarded(extraction):
    def submission(prior, answer):
        final = rf"\boxed{{{answer}}}" if extraction == "completion" else answer
        return f"{prior}\nFinal answer: {final}"

    for name, spell in [("t", "t"), ("θ", r"\theta")]:
        v = Verifier(variable=name, extraction=extraction)
        for ans in ("2", f"{name}=2", "[0,3)"):
            for claim in [
                f"{name}=±2", rf"{spell}\,\in\,\mathbb{{R}}\setminus\{{2\}}",
                rf"The solutions are \({spell} = \pm 2\).",
                rf"Thus, the domain is \({spell}∈ℝ∖{{2}}\).",
            ]:
                actual = submission(claim, ans)
                for key in (ans, f"{name}=7"):
                    result = v.verify(key, actual)
                    assert result.equivalent is None and result.side == "actual"
            for claim in ("y=±2", f"2{name}=±2", "y∈ℝ∖{2}", f"<think>{name}=±2</think>"):
                assert v.verify(ans, submission(claim, ans)).equivalent is True


def test_distinguish_a_count_and_an_independently_named_root():
    v = Verifier(completion=True)
    box = r"\boxed{2}"
    for heading in ("The number of roots is ", r"The value of \(y\) is ", "The positive root is "):
        assert v.verify("2", "x=±2.\n" + heading + box).equivalent is True
    for heading in (r"The value of \(x\) is ", "The value of x is ", "Final answer: "):
        assert v.verify("2", "x=±2.\n" + heading + box).equivalent is None
    for count in ("there are two roots", "the number of solutions is 2"):
        prior = f"x=±5, {count}.\nFinal answer: "
        assert v.verify("2", prior + box).equivalent is True
        assert v.verify("5", prior + r"\boxed{5}").equivalent is None
    claim = "The solutions are:\n" + r"\[x=\pm2\]" + "\nMore work.\n"
    assert v.verify("x=2", claim + r"\boxed{x=2}").equivalent is None


def test_interval_restrictions_survive_layout_and_record_boundaries():
    grade = Verifier(completion=True, answer_type="interval")
    end = "\n" + r"Final answer: \boxed{[1,3]}"
    assert grade.verify("[1,3]", "Intermediate x=2." + end).equivalent is True
    assert grade.verify("(1,3]", end).equivalent is False
    for claim in (
        "**x cannot equal** 2", "**x must not equal** 2", "**x is not equal to** 2",
        r"Thus, **Given that:** \( x \) > 2.", r"Given \[x\quad\] \quad > 1.",
        r"Excluding \(y=3\) and \(x=2\).", "x in ℤ.", "The domain is x ∈ ℚ.",
    ):
        for separator in ("\n", "\r\n", "\x85", "\u2028", "\u2029"):
            response = "Work." + separator + claim + end
            assert grade.verify("[1,3]", response).equivalent is None, response


def test_interval_history_keeps_the_last_substantive_record():
    grade = Verifier(completion=True, answer_type="interval")
    end = "\n" + r"Final answer: \boxed{[1,3]}"
    for sep in ("\n", "\r", "\v", "\f", "\x85", "\u2028", "\u2029"):
        work = "Earlier x != 7 arose in a calculation." + sep
        for claim in ("x in ℤ.", "xin{2}.", r"Given \(x\)$$ > 2.", r"Excluding \(z=4\) and \(x=2\)."):
            for closer in ("", "$$", r"\]"):
                text = work + claim + sep + closer + end
                assert grade.verify("[1,3]", text).equivalent is None, text
    assert grade.verify("[1,3]", "Intermediate x=2.\nNext step." + end).equivalent is True


def test_interval_respects_all_stated_exclusions():
    v = Verifier(completion=True, answer_type="interval")
    domain = "Thus, the domain is " + r"\(x \in \mathbb{R} \setminus \{0, 3\}\)." + "\n"
    final = "The solution set is " + r"\boxed{(0,3)}"
    assert v.verify("(0,3)", domain + final).equivalent is True
    assert v.verify("[0,3)", domain + final).equivalent is False
    for bad in ("[0,3)", "(0,3]", "[-1,4]"):
        assert v.verify(bad, domain + final.replace("(0,3)", bad)).equivalent is None
    for extra in (domain, "Given x>1.\n", "Given x≠2.\n", "x∈ℤ.\n", "The solutions are x=±2.\n"):
        assert v.verify("(0,3)", extra + "Simplify.\n" + domain + final).equivalent is None
    assert v.verify("(0,3)", domain + final.replace("solution set", "domain")).equivalent is None
    prior = r"Excluding \(x=0\) and \(x=3\)." + "\n"
    assert v.verify("(0,3)", prior + final).equivalent is True
    assert v.verify("(0,3)", prior.replace("x=3", "x=2") + final).equivalent is None
    for extra in ("is not equal to 2", "∉{1}", "cannot equal 1"):
        assert v.verify("(0,3)", f"x {extra}.\n" + final).equivalent is None
    for value in ("1", "1/0", "x-x", "0 or x=2", "2/3"):
        response = rf"Excluding \(x={value}\), the solution set is \boxed{{(0,3)}}"
        assert v.verify("(0,3)", response).equivalent is None
    response = r"Excluding \(x=0\) (as the function is undefined there), the solution set is \boxed{(0,3)}"
    assert v.verify("(0,3)", response).equivalent is True
    assert v.verify("(0,3)", response.replace("undefined there", "wrong")).equivalent is None


@pytest.mark.parametrize("extraction", ["completion", "final_line"])
def test_exclusion_lists_are_checked_through_the_last_field(extraction):
    v = Verifier(extraction=extraction)
    record = "[-2,-2]∪[2,2]"
    final = rf"\boxed{{{record}}}" if extraction == "completion" else record
    end = f"\nFinal answer: {final}"

    for join in (", ", " and ", ", and "):
        before = r"Excluding \(x=3\)" + join
        assert v.verify("x=±2", before + r"\(x=-3\)." + end).equivalent is True
        assert v.verify("x=±2", before + r"\(x=-2\)." + end).equivalent is None
        assert v.verify("x=±2", before + "x=-2." + end).equivalent is None

    for prefix in (
        r"Excluding \(x=3\), we also exclude \(x=2\).",
        r"Excluding \(x=3\) (except \(x=-2\)).",
        r"Excluding \(x=3\),",
        r"Excluding \(x=3\) (this is only a guess).",
        r"Excluding \(y=3\) and \(x=2\).",
        r"Exclude \(x=3\), \(x=-3\), and \(x=1/0\).",
        r"Excluding \(x=3\), we get \(x\ne 2\).",
        "x∉{2}.\nMore work.",
        "**The solutions are:**\n" + r"\[x=\pm1\]" + "\nMore work.",
        "The roots are:\n\\(\nx=±1\n\\)\nMore work.",
    ):
        assert v.verify("x=±2", prefix + end).equivalent is None, prefix
    for separator in ("\r\n", "\n", "\v", "\f", "\x85", "\u2028", "\u2029"):
        for formula in (r"x\in\mathbb{R}" + separator + r"\setminus\{2\}",
                        "x∈ℝ" + separator + "∖{2}", "x=" + separator + r"\pm 1",
                        "x" + separator + r"=\pm 1"):
            assert v.verify("x=±2", rf"Given \[{formula}\]" + end).equivalent is None


@pytest.mark.parametrize("extraction", ["completion", "final_line"])
def test_solved_intervals_and_predicates_retain_their_exclusions(extraction):
    for rubric in ("auto", "interval"):
        grade = Verifier(extraction=extraction, answer_type=rubric)
        for statement in (r"x\in[1,3]", "x=2", "x^2=4", "1<x<3", "x>=1"):
            final = rf"\boxed{{{statement}}}" if extraction == "completion" else statement
            end = "\nFinal answer: " + final
            for claim in ("Exclude y=4.", "Exclude y=4 because x=2.", "Exclude y=f(3,x=2).",
                          "Exclude y=4.\nx=2.", "Exclude x=0 and x=1/2."):
                assert grade.verify(statement, claim + end).equivalent is True
                assert grade.verify("x=1", claim + end).equivalent is False
            for claim in (
                "Exclude x=2.", r"Exclude \(x=2\).", "Exclude x=0, x=2.", "Exclude x=2,000.",
                r"Exclude \(x=0\) and x=2.", "Exclude x=4; x=2.", "Exclude x=4\nand 2.",
                r"Except for \(y=4, x=2\).", "Excluding y=4 and x=2.", "Exclude y=4 andx=2.",
                r"Exclude \[y=4\quad\text{and}\quad x=2\].", "Exclude y=4 and **x**=2.",
            ):
                for key in (statement, "x=1"):
                    result = grade.verify(key, claim + end)
                    assert result.equivalent is None and result.side == "actual", (claim, statement)


def test_exclusions_spanning_displays_and_list_items():
    grade = Verifier(completion=True, answer_type="interval")
    end = "\n" + r"Final answer: \boxed{[1,3]}"
    for sep in ("\n", "\r", "\r\n", "\v", "\f", "\x85", "\u2028", "\u2029"):
        for parts in (("**Exclude**: y=4,", "x=2."), ("Exclude y=4", "and x=2."),
                      (r"Exclude y=4 \text{and}", r"\(x=2\)."), ("Exclude y=4 and **x**", "=2."),
                      (r"Exclude \[", "y=4", "x=2", r"\]"), ("Exclude:", "y=4,", "z=3 and", "x=2.")):
            text = sep.join(parts) + end
            assert grade.verify("[1,3]", text).equivalent is None, text
    greek = Verifier(completion=True, answer_type="interval", variable="α")
    assert greek.verify("[1,3]", r"Exclude \alpha=0 and α=2." + end).equivalent is None
    assert greek.verify("[1,3]", r"Exclude \alpha=0 and α=4." + end).equivalent is True
    assert grade.verify("[1,3]", r"Exclude x=\frac{1}{2} and x=3.5." + end).equivalent is True
    assert grade.verify("[1,3]", "Exclude x=1/0 and x=4." + end).equivalent is None
    assert grade.verify("[1,3]", "Exclude " + ", ".join(["x=0"] * 8) + end).equivalent is True
    assert grade.verify("[1,3]", "Exclude " + ", ".join(["x=0"] * 9) + end).equivalent is None
    tight = Verifier(completion=True, answer_type="interval", tokens=8)
    assert tight.verify("[1,3]", "Exclude x=0." + end).equivalent is True
    assert tight.verify("[1,3]", "Exclude x=0 and x=4." + end).status == "resource_limit_exceeded"


def test_exclusions_cannot_hide_a_different_displayed_result():
    grade = Verifier(completion=True, answer_type="interval")
    end = "\n" + r"Final answer: \boxed{[1,3]}"
    for clause in (
        r"Exclude \(x=0\), we get \([1,3]\).",
        r"Exclude \(x=0\), the domain is \(x \in (0,5)\).",
    ):
        assert grade.verify("[1,3]", clause + end).equivalent is True
        assert grade.verify("[1,4]", clause + end).equivalent is False
    for clause in (
        r"Exclude x=0, we get \([1,2]\).",
        r"Exclude \(x=0\), we get \([1,2]\).",
        r"Exclude \(x=0\), the domain is \(x\in(1,4]\).",
        r"Exclude \(x=0\), the domain is \(x\in[0,5]\).",
        r"Exclude \(x=0\), we get \([1,3]\) and \([1,2]\).",
    ):
        assert grade.verify("[1,3]", clause + end).equivalent is None, clause

    part = r"For \(x<2\), simplify. Excluding \(x=0\), we get \(\left[1,2\right)\)."
    assert grade.verify("[1,3]", part + end).equivalent is None
    response = part + "\nCombining the cases," + end
    assert grade.verify("[1,3]", response).equivalent is True
    for wrong in (response.replace("<", "<="), response.replace("1,2", "1,3"),
                  response.replace("x<2", "y<2"), response.replace("cases", "terms")):
        assert grade.verify("[1,3]", wrong).equivalent is None
    radicals = (r"For \(x^2<2\), simplify. Excluding \(x=5\), we get \((-\sqrt{2},\sqrt{2})\)."
                "\nCombining the intervals,\n" + r"Final answer: \boxed{[-2,2]}")
    assert grade.verify("[-2,2]", radicals).equivalent is True
    assert grade.verify("[-2,2]", radicals.replace("<2", "<=2")).equivalent is None
    small = Verifier(completion=True, answer_type="interval", tokens=14)
    assert small.verify("[1,3]", response).status == "resource_limit_exceeded"


def test_raw_disequality_must_match_the_complete_submitted_set():
    v = Verifier(completion=True)
    prior = r"\[x\ne -4\]" + "\nIn interval notation:\n"
    whole = r"(-inf,-4)∪(-4,inf)"
    assert v.verify("x≠-4", prior + rf"\boxed{{{whole}}}").equivalent is True
    for ans in ("[-5,-4)", "(-inf,4)∪(4,inf)", "[-4,-4]"):
        assert v.verify(ans, prior + rf"\boxed{{{ans}}}").equivalent is None
    for rhs in ("1/0", "-4+x-x", "2", "-4 or x=1"):
        claim = f"x≠{rhs}\nMore work.\n"
        assert v.verify("x≠-4", claim + rf"\boxed{{{whole}}}").equivalent is None


def test_explicit_count_of_a_solved_pair_needs_consistent_cardinality():
    v = Verifier(completion=True)
    for magnitude, size in (("0", "1"), ("000", "1"), ("7", "2")):
        for count in ("0", "1", "2", "7"):
            text = f"x=±{magnitude}, the number of roots is {count}.\n" + rf"Final answer: \boxed{{{count}}}"
            assert v.verify(count, text).equivalent is (True if count == size else None)


@pytest.mark.parametrize("extraction", ["completion", "final_line"])
def test_explicit_membership_cannot_be_narrowed_to_a_single_answer(extraction):
    grade = Verifier(extraction=extraction, answer_type="interval")

    def reply(text):
        answer = rf"\boxed{{{text}}}" if extraction == "completion" else text
        return "\nFinal answer: " + answer

    assert grade.verify("x=±2", reply("x∈{2,-2}")).equivalent is True
    full = "[-2,-2]∪[2,2]"
    assert grade.verify("x=±2", r"\(x\in\{-2,2\}\)" + reply(full)).equivalent is True
    for claim in ("x∈{1,3}", r"x \notin \{2\}", "The solutions are " + r"\(x∈{3,4}\).",
                  "x in {3,4}", "x∈\n{1,2}", "x\n∉{2}", "x\n=±3", "x∈{1/0}"):
        for expected, answer in (("x=2", "x=2"), ("x=±2", full)):
            assert grade.verify(expected, claim + reply(answer)).equivalent is None, claim
    assert grade.verify("x=±2", "<think>x∉{2}</think>" + reply("x∈{-2,2}")).equivalent is True


def test_punctuated_math_span_can_follow_checked_scalar_declaration():
    grade = Verifier(completion=True)
    for heading in ["Thus, the sum is:", "The value is", "The product is:"]:
        for opening, closing in [(r"\[", r"\]"), ("$$", "$$")]:
            answer = heading + "\n" + opening + r"\boxed{7}." + closing
            assert grade.verify("7", answer).equivalent is True, answer
            assert grade.verify("8", answer).equivalent is False, answer
            for prior in ["The answer is 8.", "Only if x is positive.", "An approximate calculation.", r"\boxed{8}"]:
                assert grade.verify("7", prior + "\n" + answer).equivalent is None


def test_punctuated_amount_checks_every_link_in_the_only_calculation():
    grade = Verifier(completion=True)
    answer = "Thus, the sum is\n" + r"\[\boxed{7}.\]"
    work = r"\[5+2=21/3=7\]" + "\n"
    assert grade.prepare("7").verify(work + answer).equivalent is True
    assert grade.verify("8", work + answer).equivalent is False
    assert Verifier(completion=True, tokens=5).verify("7", work + answer).status == "resource_limit_exceeded"
    for prior in [
        r"\[2+4=7\]", r"\[5+2=6=7\]", r"\[z=7\]", r"\[1/0=7\]",
        r"\[x=3\]" + "\n" + work, r"\[1+2=3\] " + work,
        "Earlier the sum of the terms was 3.\n" + work,
        "If y = 2.\n" + work, "I retract this.\n" + work,
    ]:
        assert grade.verify("7", prior + "\n" + answer).equivalent is None, prior
    for heading in ["The sum we reject is", "The value in meters is", "The solution for item B is",
                    "The value of the integral is", "The integral is", "The sum is::", "The: sum is"]:
        assert grade.verify("7", answer.replace("the sum is", heading)).equivalent is None


def test_final_scalar_heading_cannot_override_immediate_withdrawals_or_examples():
    v = Verifier(completion=True)
    for expr in ["3", r"\sqrt{2}", r"\sqrt{1+\sqrt{2}}"]:
        for title in ("Final answer: ", "The answer is ", "**Answer:** ", ""):
            final = title + r"\boxed{" + expr + "}."
            for warning in [
                "For example:", "Here is an example.", "This is an approximation.",
                "This is only a sample.", "The following is a counterexample:",
                "I am unsure.", "I retract this.", "We withdraw this answer.",
                "Please disregard the next line.", "Do not submit this.",
                "- Do not submit this.", "2) I retract this.", r"\[\text{I withdraw this.}\]",
                r"I withdraw \(" + expr + r"\).", "Which? I withdraw this.",
                r"$\text{This is an example.}$",
                "$$\n" + r"\text{I withdraw this.}" + "\n$$", "Only when approved:",
                "Note that this answer was withdrawn.", "I   WITHDRAW    this.",
                "I withdraw the final answer.", "The final answer below is wrong:",
                "I retract that answer.", "Example, not my answer:",
                "None of the following is my answer.",
                "Here is an example of the required notation:",
                "Before submitting, note that this answer was withdrawn.",
                "Ignore the following answer.", "Only if x>0.", "If x<1:",
                "I am withdrawing this.", "We are not submitting the following.",
                "I do not stand by this.", "This is not a final answer.",
                "This is only an illustration.", "I take this back.", "Rejected:",
                "We did not submit this.", "This is a tentative answer.",
            ]:
                assert v.verify(expr, warning + "\n" + final).equivalent is None, (title, warning)
            for earlier in [
                "We rejected option C.", "Do not submit 2.", "Ignore the first case.", r"I withdraw \(2\).",
                "For example, take 1.\nWe now solve the equation.",
                "<think>For example:</think>",
            ]:
                assert v.verify(expr, earlier + "\n" + final).equivalent is True, (title, earlier)


def test_a_subject_before_a_box_cannot_hide_a_qualified_root():
    v = Verifier(completion=True)
    for label in ("For example, ", "Example: ", "Guess: ", "If x>0: ", "This is not my answer: "):
        for heading in ("The answer is ", r"The value of \(t\) is "):
            attempt = label + heading + r"\boxed{\sqrt{\pi}}."
            for key in ("sqrt(pi)", "2"):
                assert v.verify(key, attempt).equivalent is None, attempt
    good = r"Thus, the number of incorrect solutions is \boxed{3}."
    assert v.verify("3", good).equivalent is True


def test_an_explicitly_excluded_operand_requires_a_proof_of_difference():
    v = Verifier(completion=True)
    for actual, rejected in [
        ("3", r"\(x=3\)"), ("3", r"\(x=1+2\)"), ("3", r"\(9/3\)"), ("3", "sqrt(9)"), ("0", "0/2"),
        (r"\sqrt{\pi}", "sqrt(pi)"), (r"\sqrt{1+\sqrt{2}}", r"\(1/\sqrt{\sqrt{2}-1}\)"),
        ("sqrt(pi)*sqrt(pi)", "pi"), ("sqrt(pi)*sqrt(pi)", "1/0"),
    ]:
        answer = "I retract " + rejected + ".\nFinal answer: " + r"\boxed{" + actual + "}"
        assert v.verify(actual, answer).equivalent is None, answer
    for actual, rejected in [
        ("0", r"\(x=3\)"), ("3", r"\(8/3\)"), (r"\sqrt{\pi}", "2"), ("sqrt(pi)*sqrt(pi)", "3"),
    ]:
        answer = "I withdraw " + rejected + ".\nFinal answer: " + r"\boxed{" + actual + "}"
        assert v.verify(actual, answer).equivalent is True, answer
    v = Verifier(completion=True, tokens=3)
    r = v.verify("3", "I withdraw 8/3.\nFinal answer: " + r"\boxed{3}")
    assert r.status == "resource_limit_exceeded", r


def test_distinguish_illustrations_and_rejected_trials_from_submission_warnings():
    v = Verifier(completion=True)
    for statement in (
        "An example of a set attaining the bound is {1, 2, 3}.",
        "Only when n is odd do the signs agree.",
        r"Only when \(n=3\), the sum is odd.",
        r"- When \(x=2\): \(2+1=3\).",
        r"If the first two terms are 1 and 2: \(1+2 = 3\).",
    ):
        assert v.verify("3", statement + "\n" + r"Final answer: \boxed{3}").equivalent is True

    def grade(trial, subject="t"):
        response = (
            trial + " Thus, this solution is invalid.\n\n"
            + rf"Therefore, the value of \({subject}\) is \(\boxed{{3}}\)."
        )
        return v.verify("3", response).equivalent

    assert grade(r"One branch gives \(t=-3\).") is True
    assert grade(r"One branch gives \(t=3\).") is None
    assert grade(r"One branch gives \(t=03\).") is None
    assert grade(r"One branch gives \(t=1+2\).") is None
    assert grade(r"One branch gives \(t=2\).", "s") is None
    assert grade(r"One branch gives \(t=2\) or \(t=3\).") is None
    assert grade(r"Check \(1+1=2\).") is None
