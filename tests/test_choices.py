import pytest

from verimath import VerificationError, Verifier, verify
from verimath.trl import make_reward


def test_choice_framing_and_ambiguity():
    v = Verifier(completion=True, choices="ACZ")
    examples = [
        (" C ", True), (r"$\boxed{\mathrm{C}}$", True), (r"\textbf{(Z)}", False),
        ("Reasoning.\nFinal answer: (C).", True),
        (r"Therefore, the correct answer is \(\boxed{C}\).", True),
        ("**Final Answer:**\n" + r"\boxed{C}", True),
        (r"Therefore, do not choose \boxed{C}.", None),
        ("<think>Answer: A</think>\nThe final answer is $C$.", True),
        ("<think>Answer: A</think>\nThe final answer is $C$", True),
        ("Reasoning.\n" + r"\[\boxed{\text{A}}\]", False),
        ("C and Z", None), ("(C, Z)", None), ("B", None), ("c", None), ("Ｃ", None),
        ("Answer: A\nFinal answer: C", None), ("Answer: A\n" + r"\boxed{C}", None),
        (r"\boxed{A} or \boxed{C}", None), (r"Do not choose \boxed{C}.", None),
        ("<think>Final answer: C", None), ("Answer:: C", None),
        (r"Final answer: C \times \boxed{C}", None), ("C+0", None), ("C is incorrect.", None),
    ]
    assert [r.equivalent for r in v.verify_batch([("C", s) for s, _ in examples])] == [y for _, y in examples]
    assert verify("C", "C").equivalent is None
    assert Verifier(choices="ACZ").verify("C", "Final answer: C").equivalent is None
    with pytest.raises(VerificationError) as e:
        v.prepare("B")
    assert e.value.result.side == "expected"
    with pytest.raises(ValueError, match="either"):
        Verifier(variable="a", choices="AB")


def test_choices_respect_limits_and_training_policy():
    for v, text in [(Verifier(choices="AB", tokens=1), "(A)"),
                    (Verifier(choices="AB", depth=1), r"\text{(A)}"),
                    (Verifier(choices="AB", input_bytes=4), "     A"),
                    (Verifier(choices="AB", work=4), " A ")]:
        failure, good = v.verify_batch([("A", text), ("A", "A")])
        assert (failure.status, failure.side) == ("resource_limit_exceeded", "actual")
        assert good.equivalent is True
    wrong = Verifier(choices="ABC").verify("A", "  " + r"\text{D}")
    assert (wrong.status, wrong.offset) == ("unsupported_expression", 8)
    reward = make_reward(choices="ABC")
    assert reward(["A", "(B)", "A or B", r"Final: \boxed{A}"], ["A"] * 4) == [1., 0., None, 1.]
