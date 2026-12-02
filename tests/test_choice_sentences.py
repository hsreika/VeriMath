"""A choice declaration following a calculation, and conflicting declarations in prose."""
import pytest

from verimath import Verifier
from verimath.trl import make_reward


def test_choose_after_a_calculation_on_the_same_line():
    grader = Verifier(completion=True, choices="ABCD")
    rows = [
        ("I get 4. Therefore, the correct answer is B.", True),
        (r"The sum is \(2+2=4\). Thus, the answer is \(\boxed{(C)}\).", False),
        ("We get 1.25.\tHence, my final answer is (B).", True),
        ("We get 1.25. So, Final answer: D", False),
        ("The result is 2.5. Therefore, the answer is B or C.", None),
        ("The result is 2. Therefore, the answer is E.", None),
        ("Only option C gives 2. Therefore, the correct answer is B.", None),
        ("Suppose we obtain 2. Therefore, the correct answer is B.", None),
        ("For example:\nThe result is 2. Therefore, the answer is B.", None),
        ("Do not use the next line.\nThe result is 2. Thus, the answer is B.", None),
        ("We obtain 2; therefore, the answer is B.", None),
        ("The result is 2. The answer is B.", None),
        (r"The result is 2. Therefore, the answer is \(2\times\boxed{B}\).", None),
        (r"The result is 2. Therefore, the answer is not \(\boxed{B}\).", None),
        ("The value is 4. Therefore, the answer is B.\nFinal answer: C", None),
    ]
    actual = [s for s, _ in rows]
    expected = [decision for _, decision in rows]
    assert [r.equivalent for r in grader.verify_batch([("B", s) for s in actual])] == expected
    assert make_reward(choices="ABCD")(actual, ["B"] * len(rows)) == [
        float(v) if v is not None else None for v in expected
    ]
    assert Verifier(choices="ABCD").verify("B", actual[0]).equivalent is None
    assert Verifier(extraction="final_line", choices="ABCD").verify("B", actual[0]).equivalent is None
    # A textual sentence does not declare a bare numerical result under the math rubric.
    assert Verifier(completion=True).verify("2", "We obtain 2. Thus, the answer is 2.").equivalent is None


@pytest.mark.parametrize("key,first,options", [("B", "A", {"choices": "AB"}), ("2", "1", {})])
def test_an_earlier_explicit_answer_in_prose_cannot_be_overwritten(key, first, options):
    prepared = Verifier(completion=True, **options).prepare(key)
    for separator in (". ", "!\t", "?  ", "; "):
        earlier = f"π checked{separator}The correct answer is {first}."
        for last in (f"Final answer: {key}", rf"\boxed{{{key}}}", f"### Final Answer\n{key}"):
            result = prepared.verify(earlier + "\n" + last)
            assert (result.status, result.side) == ("inconclusive", "actual")
        # The marked final-line protocol explicitly allows earlier reasoning.
        assert Verifier(extraction="final_line", **options).verify(
            key, earlier + "\nFinal answer: " + key).equivalent
    conflict = "π checked. The correct answer is " + first + ".\n" + rf"\boxed{{{key}}}"
    assert prepared.verify(conflict).offset == conflict.encode().index(b"\\boxed")
    assert prepared.verify(f"π checked. **Final Answer:** {first}.\nFinal answer: {key}").equivalent is None
    assert prepared.verify("<think>" + conflict + "</think>\nFinal answer: " + key).equivalent


def test_sentence_boundaries_leave_source_offsets_and_input_limits_intact():
    answer = "π exceeds 3. Therefore, the correct answer is E."
    result = Verifier(completion=True, choices="AB").verify("B", answer)
    assert (result.status, result.offset) == ("unsupported_expression", answer.encode().rindex(b"E"))
    many = ("v. " * 12000) + "We obtain 2. Therefore, the answer is B."
    assert Verifier(completion=True, choices="AB").verify("B", many).equivalent
    assert Verifier(completion=True, choices="AB", input_bytes=1000).verify("B", many).status == "resource_limit_exceeded"
