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
    assert Verifier(completion=True).verify(key, display + final).equivalent is None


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
