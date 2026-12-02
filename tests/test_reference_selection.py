import pytest

from verimath import Verifier
from verimath._references import grade_references


@pytest.mark.parametrize("config,keys,actual,index,status", [
    ({}, ["1", "2"], "3", 1, "not_equivalent"),
    ({}, ["0", "x<1", "x>3"], "1", 2, "inconclusive"),
    ({}, ["x<1", "2", "1"], "1", 3, "equivalent"),
    ({"extraction": "completion"}, ["0", "3"], "推理\n" + r"\boxed{3+}", 1, "parse_failure"),
    ({"extraction": "final_line"}, ["0", "3"], "計算\nFinal answer: 3", 2, "equivalent"),
    ({"extraction": "gsm8k"}, ["work\n#### -1", "#### 3"], "work\nA: 3", 2, "equivalent"),
    ({"unit": "cm²", "require_unit": True}, ["22", "94"], "94", 1, "inconclusive"),
    ({"unit": "cm²"}, ["22", "94"], "1 s", 1, "not_equivalent"),
    ({}, ["1", "2"], "\ud800", 1, "parse_failure"),
    ({"input_bytes": 4}, ["1", "2"], "数学", 1, "resource_limit_exceeded"),
    ({"abs_tol": ".01", "work": 19}, ["2", "3", "sqrt(2)"], "sqrt(2)", 3, "equivalent"),
    ({"abs_tol": ".01", "work": 16}, ["2", "sqrt(2)"], "sqrt(2)", 1, "resource_limit_exceeded"),
    ({}, ["3", "x/x"], "3", 2, "unsupported_expression"),
    ({}, ["3", "x/x"], "\ud800", 2, "unsupported_expression"),
])
def test_shared_candidate_preserves_the_selected_comparison(config, keys, actual, index, status):
    verifier = Verifier(**config)
    selected, result = grade_references(verifier, iter(keys), actual)
    assert (selected, result.status) == (index, status)
    single = verifier.verify(keys[index - 1], actual)
    for field in ("status", "equivalent", "message", "side", "offset", "witness"):
        assert getattr(result, field) == getattr(single, field)
