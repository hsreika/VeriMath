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


@settings(max_examples=24, derandomize=True, deadline=None)
@given(st.integers(-5, 5), st.integers(1, 6))
def test_bound_rational_rules_match_formulas_and_domains(root, k):
    v = Verifier()
    key = v.prepare(f"f(x)=(x-{root}+{k})/(x-{root})")
    same = v.prepare(f"f(t)=1+{k}/(t-{root})")
    assert key.compare(same).equivalent is True
    assert same.compare(key).equivalent is True
    # The second hole is distinct, even when the first one is zero.
    assert key.verify(f"f(u)=1+{k}/(u-{root})+0/(u-{root + 1})").equivalent is None
    assert key.verify(f"g(u)=1+{k}/(u-{root})").equivalent is None
    assert key.verify(f"f(u)=1+{k+1}/(u-{root})").equivalent is None


def test_rational_definitions_retaining_original_exclusions():
    v = Verifier()
    key = v.prepare("h(x)=x+1")
    assert key.verify(r"h(t)=\frac{(t+1)*(t^2+1)}{t^2+1}").equivalent is True
    for actual in (
        "h(t)=(t^2-1)/(t-1)", "h(t)=1/(1/(t+1))", "h(t)=t+1+0/t",
        "h(t)=t+1+0/(t-t)", "h(t)=1/(1/(u+1))", "h(2)=3", "t+1",
        "h(t)=t+1, t>1", "h(t)=t+1/2t", "h(t)=t^-1",
    ):
        assert key.verify(actual).equivalent is None, actual
    assert v.verify("h(t)=t/t", "h(x)=1+0/x").equivalent is True
    assert v.verify("h(t)=t/t", "h(x)=1").equivalent is None
    assert v.verify("y=x/x", "y=x/x").equivalent is None
    assert v.verify("a_n=n/n", "a_n=n/n").equivalent is None


def test_rational_rules_need_an_unconditional_definition_and_share_limits():
    key = Verifier(completion=True).prepare("g(x)=(x+1)/(x-1)")
    result = r"\boxed{g(t)=1+2/(t-1)}"
    assert key.verify("Final answer: " + result).equivalent is True
    for prefix in ("The polynomial is ", "Let t=0.\n", "Only for t>1.\n",
                   r"\[g(x)=1+3/(x-1)\]" + "\nFinal answer: "):
        assert key.verify(prefix + result).equivalent is None
    assert key.verify(result + " except at t=2").equivalent is None
    for options in (dict(degree=1), dict(tokens=9), dict(work=9)):
        r = Verifier(**options).verify("g(x)=x", "g(t)=(t^2-1)/(t-1)")
        assert r.status == "resource_limit_exceeded"


def test_named_domain_clauses_use_only_bound_input_and_keep_all_holes():
    v = Verifier()
    key = v.prepare("f(x)=(x^2-1)/(x-1)")
    for text in ("f(u)=u+1, u!=1", r"f(t)=t+1; t^2-2*t+1\ne0",
                 "f(x)=x+1, 1/(x-1)!=0", "f(t)=t+1, t!=1, t^2!=-1"):
        assert key.verify(text).equivalent is True, text
    for text in ("f(u)=u+1, u!=2", "f(u)=u+1, x!=1", "f(t)=t+1; t!=1; t!=2",
                 "f(t)=t+1, t>1", "f(t)=t+1, t!=t", "f(t)=t+1, 1!=2",
                 "f(t)=t+1, t!=1 or t!=2", "f(t)=t+1, t!=1,"):
        assert key.verify(text).equivalent is None, text
    assert v.verify("f(t)=t+1, t!=0", "f(u)=u+1").witness is None
    assert v.verify("y=x, x!=0", "y=x, x!=0").equivalent is None
