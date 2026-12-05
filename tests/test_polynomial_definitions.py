from hypothesis import given, settings, strategies as st

from verimath import Verifier


@settings(max_examples=36, derandomize=True, deadline=None)
@given(st.integers(-8, 8), st.integers(1, 6))
def test_bound_parameter_and_constant_separation(n, scale):
    key = Verifier().prepare(f"f(x)=(x-{n})^2/{scale}")
    expanded = f"(u^2-{2*n}*u+{n*n})/{scale}"
    assert key.verify(f"f(u)={expanded}").equivalent is True
    assert key.verify(f"f(u)={expanded}+1").equivalent is False
    assert key.verify(f"f(u)={expanded}+u").equivalent is None
    assert key.verify(f"g(u)={expanded}").equivalent is None


def test_definition_shares_resource_limits_and_keeps_offsets():
    text = r"h\left(t\right)=t"
    assert Verifier(tokens=8, depth=1).verify(text, "h(y)=y").equivalent is True
    for limits in (dict(tokens=7), dict(depth=0), dict(work=5), dict(timeout_ms=0)):
        assert Verifier(**limits).verify(text, text).equivalent is None
    assert Verifier(degree=2).verify("h(t)=t^3", "h(t)=t^3").status == "resource_limit_exceeded"
    actual = "<think>π</think>\n" + r"Final answer: \boxed{h(t)=t+z}"
    res = Verifier(completion=True).verify("h(x)=x", actual)
    assert (res.side, res.offset) == ("actual", actual.encode().index(b"z"))
    ambient = Verifier(variable="f")
    assert ambient.verify("f*f", "f^2").equivalent is True
    assert ambient.verify("f(t)=t", "f(t)=t").equivalent is None
