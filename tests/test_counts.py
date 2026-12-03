from math import comb, factorial

from hypothesis import given, settings, strategies as st
from verimath import Verifier


@settings(derandomize=True, deadline=None)
@given(st.integers(0, 700), st.integers(0, 700), st.sampled_from(["binom", "dbinom", "tbinom"]))
def test_count_matches_standard_library_and_rejects_neighbor(n, k, command):
    key = Verifier(answer_type="count").prepare(rf"\{command}{{{n}}}{{{k}}}")
    exact = comb(n, k)
    assert key.verify(str(exact)).equivalent is True
    assert key.verify(str(exact + 1)).equivalent is False


def test_factorials_match_python_across_the_bit_boundary():
    grader = Verifier(answer_type="count")
    # Check every fitting argument, the first overflow and recovery with the same grader.
    for n in range(172):
        exact = factorial(n)
        if exact.bit_length() > 1024:
            assert grader.verify("1", f"{n}!").status == "resource_limit_exceeded"
        else:
            key = grader.prepare(f"{n}!")
            assert key.verify(str(exact)).equivalent is True
            assert key.verify(str(exact + 1)).equivalent is False
    assert grader.verify("6", "3!").equivalent is True


def test_factorial_precedence_domains_and_limits():
    grader = Verifier(answer_type="count")
    for key, answer in [("36", "3!^2"), ("40320", "(2^3)!"), ("1", "-3!+7"),
                        ("720", "(3!)!"), ("6", "(9/3)!"), ("10", r"\frac{5!}{3!*2!}"),
                        ("720", r"\binom{4}{2}!"), ("15", r"\binom{3!}{2}")]:
        assert grader.verify(key, answer).equivalent is True, answer
    for answer in ["(-2)!", "(1/2)!", "x!", "3!!", "3! !", "!3", "3\n!", "3!2!", "2^3!",
                   "3!=2", r"3\!", "1/0!+1/0"]:
        assert grader.verify("1", answer).equivalent is None, answer
    assert Verifier().verify("120", "5!").equivalent is None
    assert Verifier().verify("x!=0", "0!=x").equivalent is True
    assert Verifier(answer_type="count", bits=8).verify("1", "6!").status == "resource_limit_exceeded"
    assert Verifier(answer_type="count", work=50).verify("1", "80!").status == "resource_limit_exceeded"
    huge = "9" * 70 + "!"
    result = grader.verify("1", huge)
    assert (result.status, result.side, result.offset) == ("resource_limit_exceeded", "actual", len(huge)-1)


def test_factorial_in_prose_needs_unambiguous_math():
    assert Verifier(answer_type="count").verify("3!", "6").equivalent is True
    for mode in ["completion", "final_line"]:
        g = Verifier(answer_type="count", extraction=mode)
        for answer in [r"Final answer: \(3!\)", r"Final answer: \boxed{3!}", "Final answer: 3!+0"]:
            assert g.verify("6", answer).equivalent is True
        for key in ["3", "6"]:
            answer = "数学\nFinal answer: 3!"
            r = g.verify(key, answer)
            assert (r.status, r.side, r.offset) == ("inconclusive", "actual", len(answer.encode())-1)
            assert g.verify(key, r"Final answer: $\boxed{3}!$").equivalent is None
    for g in [Verifier(completion=True), Verifier(answer_type="count", completion=True)]:
        for operand in [r"5!\boxed{2}", r"(2+3)! $\boxed{2}$", r"n!!\boxed{2}"]:
            assert g.verify("2", operand).equivalent is None, operand
        assert g.verify("2", r"Done! \boxed{2}").equivalent is True
        assert g.verify("2", "We first computed 5!\n" + r"\boxed{2}").equivalent is True


def test_count_rubric_and_column_vector_ambiguity():
    grader = Verifier(answer_type="count", completion=True)
    vector = r"\binom{3}{2}"
    assert Verifier().verify(vector, "3").equivalent is None
    assert Verifier(answer_type="tuple").verify("(3,2)", vector).equivalent is None
    assert grader.verify("3", vector).equivalent is True
    assert grader.verify("60", r"Final answer: \boxed{3\tbinom{6}{3}}").equivalent is True
    assert grader.verify("100", r"\binom{\binom{5}{2}}{1}^2").equivalent is True
    assert grader.verify("10", r"\binom{3+2}{4/2}").equivalent is True
    for answer in [r"\binom{x}{2}", r"\binom{3.5}{2}", r"\binom{-1}{0}", r"\binom{3}{-1}",
                   "x-x", "-1", "1/2", "1=1", "1/0", r"1/2\binom{3}{2}", "2\n" + vector,
                   r"\binom{5}2", r"\binom 52", r"Final answer: \binom{5}\boxed{2}"]:
        assert grader.verify("2", answer).equivalent is None, answer


def test_count_bit_work_limits_original_offsets_and_recovery():
    small = Verifier(answer_type="count", bits=8)
    assert small.verify("252", r"\binom{10}{5}").equivalent is True
    assert small.verify("1", r"\binom{11}{5}").status == "resource_limit_exceeded"
    assert small.verify("0", r"\binom{4}{5}").equivalent is True
    huge = "1" + "0" * 100
    count = Verifier(answer_type="count", completion=True)
    assert count.verify("1", rf"\binom{{{huge}}}{{{huge}}}").equivalent is True
    assert count.verify(huge, rf"\binom{{{huge}}}{{1}}").equivalent is True
    prefix = "計算\nFinal answer: "
    refused = count.verify("0", prefix + rf"\binom{{{huge}}}{{{huge}/2}}")
    assert (refused.status, refused.side, refused.offset) == ("resource_limit_exceeded", "actual", len(prefix.encode()))
    limited = Verifier(answer_type="count", work=120)
    assert limited.verify("1", r"\binom{500}{250}").status == "resource_limit_exceeded"
    assert limited.verify("1", r"\binom{0}{0}").equivalent is True
