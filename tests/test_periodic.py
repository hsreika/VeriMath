"""Compare the native rubric to integer membership over a complete period."""
from math import lcm
from random import Random

from verimath import Verifier


def notation(parts):
    return " ∪ ".join(f"{{({a}+({d})*k)/12 | k∈ℤ}}" for a, d in parts)


def members(parts, period):
    return {i for i in range(period) if any((i-a) % abs(d) == 0 for a, d in parts)}


def test_small_unions_against_independent_membership():
    rng = Random(2741)
    verifier = Verifier(answer_type="periodic")
    for trial in range(48):
        left = [(rng.randrange(-12, 13), rng.choice([-6, -1, 2, 3, 4, 6])) for _ in range(rng.randrange(1, 4))]
        a, d = left[0]
        if trial % 2:
            right = [(a, 2*d), (a+d, -2*d), *left[1:]]
        else:
            right = [(a+1, d), *left[1:]]
        period = lcm(*(abs(step) for _, step in left+right))
        equal = members(left, period) == members(right, period)
        assert verifier.verify(notation(left), notation(right)).equivalent is equal


def test_limits_and_prepared_comparison():
    grader = Verifier(answer_type="periodic")
    key = grader.prepare("{2k|k in Z} ∪ {19999k|k in Z}")
    assert key.verify("{2n|n in Z} ∪ {20001n|n in Z}").status == "resource_limit_exceeded"
    assert key.verify("{19999n|n in Z} ∪ {2n|n in Z}").equivalent is True
    repeated = " ∪ ".join(["{2k|k in Z}"]*33)
    assert grader.verify("2k,k in Z", repeated).status == "resource_limit_exceeded"
    assert grader.verify("k,k in Z", "k" + "("*36 + "k" + ")"*36 + ",k in Z").equivalent is None
    assert Verifier().verify("k,k in Z", "k,k in Z").equivalent is None


def test_restrictions_cannot_be_hidden_by_a_later_answer_heading():
    grader = Verifier(answer_type="periodic", completion=True)
    for prior in [
        "Only even n are permitted.",
        "Only one family is shown.",
        "Restrict the index n to even integers.",
        "The formula holds only for natural n.",
    ]:
        text = prior + "\nSimplify.\nFinal answer: " + r"\boxed{x=2n,n in Z}"
        assert grader.verify("x=2n,n in Z", text).equivalent is None
        assert grader.verify("x=4n,n in Z", text).equivalent is None
    full = r"<think>Only even n are permitted.</think>Thus \boxed{x=2n,n in Z}"
    assert grader.verify("x=2n,n in Z", full).equivalent is True
    assert grader.verify("x=4n,n in Z", full).equivalent is False


def test_boxed_index_restriction_diagnostic():
    grader = Verifier(answer_type="periodic", completion=True)
    text = "解答\nWith k odd, use " + r"\boxed{k,k\in\mathbb{Z}}."
    verdict = grader.verify("k,k in Z", text)
    assert (verdict.status, verdict.side, verdict.offset) == (
        "inconclusive", "actual", text.encode().index(b"\\boxed"))
    assert grader.verify("k,k in Z", r"\boxed{k} where k is any integer.").equivalent is True
