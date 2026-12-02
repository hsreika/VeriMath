"""An approximate submission names its own value, while the question supplies the bound."""
import json
import subprocess
import sys

from verimath import Verifier
from verimath.trl import make_reward_from_columns


def test_positive_tolerance_and_original_offsets():
    v = Verifier(completion=True, abs_tol=".01")
    inside = [
        r"The answer is approximately $\boxed{3.01}$.",
        r"Thus, the value of \(x\) is approximately \(3.01\).",
        "### Final Answer\nThe sum of the series with an error estimate of $0.01$ is approximately:\n"
        r"\[" "\n" r"\boxed{3.01}" "\n" r"\]",
        r"The value of \(π-π+3\) is approximately \(3.01\).",
        "Answer: approximately\n3.01",
        "Final answer: approximately:\n" r"\[" "\n3.01\n" r"\]",
        "**Answer:** approximately $3.01$",
    ]
    assert all(v.prepare("3").verify(text).equivalent is True for text in inside)
    assert [r.equivalent for r in v.verify_batch([("3", text) for text in inside])] == [True] * len(inside)
    assert v.verify("3", "The result is approximately 3.010001").equivalent is False
    assert v.verify("3", r"The result with accuracy 1 is approximately $\boxed{3.5}$").equivalent is False
    for options in ({}, {"abs_tol": "0"}, {"unit": "m"}):
        assert Verifier(completion=True, **options).verify("3", inside[0]).equivalent is None
    assert Verifier(abs_tol=".01").verify("3", inside[0]).equivalent is None
    assert v.verify("Final answer: approximately 3", "3").side == "expected"
    text = "計算.\nThe result is approximately " + r"$\boxed{3/0}$"
    failed = v.verify("3", text)
    assert (failed.status, failed.side, failed.offset) == ("inconclusive", "actual", text.encode().index(b"/"))


def test_qualifiers_operands_and_conflicting_answers():
    box = r"$\boxed{3}$"
    texts = [
        "This might be approximately " + box, "The answer is not approximately " + box,
        "The upper bound is approximately " + box, "The result is at least approximately " + box,
        "Do not submit approximately " + box, "The answer is approximately either " + box,
        "If the estimate is approximately " + box, "The result is approximately " + box + " or 4",
        "Do not report this answer:\nThe value is approximately " + box,
        "Do not report this answer.\n**Final Answer:**\nThe value is approximately " + box,
        "Do not report the following:\nAnswer: approximately 3",
        "You should not use the following paragraph.\nThe sum is approximately " + box,
        "This is a hypothetical.\nAnswer: approximately 3",
        "If this assumption holds,\nThe result is approximately " + box,
        "Final answer: 4\nThe answer is approximately " + box,
        "The result is approximately 4.\nThe value is approximately " + box,
        "The sum is approximately:\n4\nAnswer: approximately 3",
        "The result is approximately " + box + "\nFinal answer: 4",
        r"The value of $x$ or $y$ is approximately " + box,
        r"The value of $x\)$ is approximately " + box,
        r"The value of $\text{wrong guess}$ is approximately " + box,
        r"The sum with accuracy $\frac{1}{0}$ is approximately " + box,
        r"The result is approximately $1+\boxed{3}$",
        r"The result is approximately 3 + \boxed{3}",
        "Answer: approximately approximately 3",
        "Final answer: approximately 4\nFinal answer: approximately 3",
    ]
    v = Verifier(abs_tol=".01", completion=True)
    assert [r.equivalent for r in v.verify_batch([("3", text) for text in texts])] == [None] * len(texts)


def test_declared_final_line_units_and_per_row_rubrics():
    final = Verifier(abs_tol=".01", extraction="final_line")
    assert final.verify("3", "Working\nFinal answer: approximately 3.01").equivalent is True
    assert final.verify("3", "Final answer: approximately 3.02").equivalent is False
    assert final.verify("3", "Final answer: approximately 4\nFinal answer: approximately 3").equivalent is None
    rows = [
        dict(expected="3", actual="Final answer: approximately 3.01", abs_tol=".01"),
        dict(expected="3", actual="Final answer: approximately 3.01"),
        dict(expected="3", actual=r"The value is approximately $\boxed{301}$ cm.", abs_tol=".01", unit="m"),
        dict(expected="3", actual=r"The value is approximately $\boxed{302}$ cm.", abs_tol=".01", unit="m"),
    ]
    result = subprocess.run([sys.executable, "-Im", "verimath", "batch", "--completion"],
                            input="\n".join(map(json.dumps, rows)), text=True, capture_output=True, check=True)
    assert [json.loads(line)["result"]["status"] for line in result.stdout.splitlines()] == [
        "equivalent", "unsupported_expression", "equivalent", "not_equivalent"]
    assert make_reward_from_columns(workers=2)(
        [r["actual"] for r in rows], [r["expected"] for r in rows],
        abs_tol=[r.get("abs_tol") for r in rows], unit=[r.get("unit") for r in rows]) == [1., None, 1., 0.]
