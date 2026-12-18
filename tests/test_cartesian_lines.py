from hypothesis import given, settings, strategies as st

from verimath import Verifier


def test_declared_plane_equations_can_confirm_one_display():
    grade = Verifier(variables="y,x", completion=True)
    equation = r"\frac{x^2}{4}+y^2=1"
    display = "\\[\n" + equation + "\n\\]\n"
    final = r"Thus, the equation of the ellipse is \(\boxed{\dfrac{x^2}{4}+y^2=1}\)."
    key = "x^2+4y^2=4"
    assert grade.verify(key, display + final).equivalent is True
    assert grade.verify(key, "Substituting:\n" + display + final).equivalent is True
    line = "The equation of the line is " + r"\boxed{x+y=0}."
    assert grade.verify("x+y=1", "\\[x+y=0\\]\n" + line).equivalent is False
    for prior in ["For x>0:\n", "One example:\n", "Case two:\n", "Answer: x=y\n", "Discard this:\n",
                  "The equation of the line is x=y.\nSubstituting:\n", "Only part of the curve:\n"]:
        assert grade.verify(key, prior + display + final).equivalent is None
    for bad in [display.replace("=1", "=0"), display + display, display.replace(r"\]", ""), r"\boxed{2}"]:
        assert grade.verify(key, bad + final).equivalent is None
    assert grade.verify(key, display + final.replace("ellipse", "arc")).equivalent is None
    auto = Verifier(completion=True)
    assert auto.verify(key, display + final).equivalent is True
    assert auto.verify("x+y=1", "\\[x+y=0\\]\n" + line).equivalent is None
    assert auto.verify(key, display.replace("=1", "=0") + final).equivalent is None


def test_display_must_prove_the_same_equation_under_one_budget():
    key = "x+y=1"
    final = r"The equation of the tangent line is \boxed{x+y=1}."
    for options in ({}, {"variables": "y,x"}):
        v = Verifier(completion=True, **options)
        for display in (r"\[2-2y=2x\]", "$$y=1-x$$", r"\[x+y-1=0\]"):
            assert v.verify(key, display + "\n" + final).equivalent is True
            assert v.verify(key, display + "\n" + r"\[\boxed{x+y=1}\]").equivalent is True
            assert v.verify(key, display + "\n" + r"\[\boxed{x+y=2}\]").equivalent is None
            assert v.verify(key, "x+y=2.\nSimplifying:\n" + display + "\n" + final).equivalent is None
        for display in (r"\[x+y=2\]", r"\[(x+y-1)^2=0\]", r"\[x+y-1\]",
                        r"\[x+y=1=2\]", r"\[x+y=1\] or", r"\[x/y=1\]",
                        r"Only if x>0: \[x+y=1\]", r"Discard: \[x+y=1\]"):
            assert v.verify(key, display + "\n" + final).equivalent is None, display
        response = "<think>π</think>\n" + r"\[y=1-x\]" + "\n" + final
        limited = Verifier(completion=True, tokens=9, **options)
        result = limited.verify(key, response)
        assert (result.status, result.side, result.offset) == (
            "resource_limit_exceeded", "actual", response.encode().index(b"y="))
        assert Verifier(completion=True, tokens=10, **options).verify(key, response).equivalent is True
        assert limited.verify(key, final).equivalent is True


def test_unwrapped_boxes_retain_the_line_boundary_after_prior_work():
    v = Verifier(completion=True)
    assert v.verify(r"\text{true}", "The arithmetic agrees.\n\n" + r"\boxed{True}").equivalent is True
    assert v.verify(r"\text{true}", "The arithmetic agrees.\n\n" + r"\boxed{False}").equivalent is False
    assert v.verify("x+y=1", "\\[x+y=1\\]\n" + r"\[\boxed{x+y=1}\]").equivalent is True
    assert v.verify("x+y=1", r"\[x+y=1\]\boxed{x+y=1}").equivalent is None


@settings(max_examples=30, derandomize=True, deadline=None)
@given(st.integers(-12, 12), st.integers(1, 8), st.integers(-4, 4))
def test_affine_coefficients_under_rewriting(m, q, b):
    line = Verifier().prepare(f"y=({m}*x+{b})/{q}")
    split = f"({m}/{q})*x+({b}/{q})"
    assert line.verify(f"y={split}").equivalent is True
    assert line.verify(f"y={split}+1").equivalent is False
    assert line.verify(f"y={split}+x").equivalent is None


def test_cartesian_syntax_scope_limits_and_diagnostics():
    key = "y=x"
    assert Verifier(tokens=3, depth=0).verify(key, key).equivalent is True
    assert Verifier(tokens=2).verify(key, key).status == "resource_limit_exceeded"
    assert Verifier(degree=0).verify(key, key).status == "resource_limit_exceeded"
    assert Verifier(variable="t").verify(key, key).equivalent is None
    # The explicit y-variable rubric still parses ordinary one-dimensional predicates.
    assert Verifier(variable="y").verify("y=1", "2*y=2").equivalent is True
    response = "<think>π</think>\n" + r"Final answer: \boxed{y=x+z}"
    wrong = Verifier(completion=True).verify(key, response)
    assert (wrong.side, wrong.offset) == ("actual", response.encode().index(b"z"))
