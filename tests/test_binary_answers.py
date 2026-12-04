from verimath import Verifier


def test_binary_answers_keep_question_family_across_preparations():
    v = Verifier()
    for yes, no in (("yes", "no"), ("true", "false")):
        ref = v.prepare(yes)
        assert ref.verify(r"\text{" + yes.title() + "}").equivalent is True
        assert ref.verify(no).equivalent is False
        for other in ("true" if yes == "yes" else "yes", "0", "1"):
            assert ref.verify(other).equivalent is None
    assert Verifier(choices="YN").verify("Y", "Yes").equivalent is None


def test_binary_limits_and_offsets_are_local_to_each_operand():
    wrapped = r"\text{Yes}"
    assert Verifier(tokens=4, depth=1).verify("yes", wrapped).equivalent is True
    for settings in (dict(tokens=3), dict(depth=0)):
        ref = Verifier(**settings).prepare("yes")
        assert ref.verify(wrapped).status == "resource_limit_exceeded"
        assert ref.verify("Yes").equivalent is True
    response = "<think>π</think>\nIf the claim held.\n" + r"Final answer: \boxed{Yes}"
    result = Verifier(completion=True).verify("yes", response)
    assert result.equivalent is None
    assert (result.side, result.offset) == ("actual", response.encode().index(b"Yes"))
