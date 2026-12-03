from math import comb

from hypothesis import given, settings, strategies as st
from verimath import Verifier


@settings(derandomize=True, deadline=None)
@given(st.integers(0, 700), st.integers(0, 700), st.sampled_from(["binom", "dbinom", "tbinom"]))
def test_count_matches_standard_library_and_rejects_neighbor(n, k, command):
    key = Verifier(answer_type="count").prepare(rf"\{command}{{{n}}}{{{k}}}")
    exact = comb(n, k)
    assert key.verify(str(exact)).equivalent is True
    assert key.verify(str(exact + 1)).equivalent is False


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
