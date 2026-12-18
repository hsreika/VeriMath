from fractions import Fraction

from hypothesis import given, settings, strategies as st

from verimath import Verifier


@settings(max_examples=80, derandomize=True, deadline=None)
@given(st.integers(1, 999_999_999), st.integers(1, 999_999_999),
       st.integers(1, 999_999_999), st.integers(-99, 99))
def test_flat_lines_agree_with_grouped_polynomials(a, b, c, k):
    # Compare a short linear combination with a grouped expression that
    # requires general polynomial arithmetic, including the zero intercept.
    short = rf"\frac{{{a}}}{{{b}}}x-\frac{{{c}}}{{{a}}}y={k}"
    grouped = f"({a*a}*x)-({b*c}*y)={k*a*b}"
    v = Verifier()
    assert v.verify(grouped, short).equivalent is True
    assert v.verify(short, grouped+"+1").equivalent is None
    assert v.verify(short, short.replace("}x", "}\nx")).equivalent is None


def test_signed_fraction_products_and_large_coefficient_fallback():
    v = Verifier()
    for a in (-2**31-1, -2**31, -1, 0, 1, 2**31-1, 2**31, 2**80):
        for b in (-2**31, -1, 1, 2**31-1, 2**31+1):
            for expected, expr in [(Fraction(a, b), f"({a})/({b})"),
                                   (Fraction(a*b, 15), f"(({a})/3)*(({b})/5)")]:
                assert v.verify(str(expected), expr).equivalent is True
                assert v.verify(str(expected+1), expr).equivalent is False
    assert v.verify("x+y=1", r"x+\frac{1}{0}y=1").equivalent is None
    assert Verifier(bits=6).verify("x+y=1", "100x+100y=100").status == "resource_limit_exceeded"


def test_construction_checks_the_given_and_target_in_separate_steps():
    key = "2x-y=3"
    intro = r"To find the equation of the line passing through point \(A(2,1)\) and parallel to the line \(2x-y=-3\):"
    setup = r"Convert the given line to slope-intercept form: \[2x-y=-3 \implies y=2x+3\]"
    target = r"Use the point-slope form: \[y-1=2(x-2) \implies y=2x-3\]"
    check = r"Substituting \(x=2\) and \(y=1\) into \(2x-y=3\) confirms the point."
    final = r"Thus, the equation of the line is \(\boxed{2x-y=3}\)."
    text = "\n".join((intro, setup, target, check, final))
    v = Verifier(completion=True)
    assert v.verify(key, text).equivalent is True
    assert v.verify("y=2x+3", text).equivalent is None
    assert Verifier().verify(key, text).equivalent is None
    for old, new in [
        ("(2,1)", "(2,3)"), ("parallel", "perpendicular"), ("point", "midpoint"),
        ("2x-y=-3", "x-y=-3"), ("y=2x+3", "y=2x-3"), ("y-1", "y+1"),
        ("x=2", "x=3"), ("y=1", "y=0"), ("and "+r"\(y=1\)", ""),
        (target, ""), (target, r"Use the point-slope form: \(y-y_1=m(x-x_1)\)"),
        (setup, r"The equation of the line is \(2x-y=-3\)."),
        (setup, r"The desired line in slope-intercept form: \(y=2x+3\)."),
        (setup, r"The desired line in slope-intercept form \(y=mx+b\): \[y=2x+3\]"),
        (setup, r"Convert the given line: \(2x-y=-3\) + 2."),
        ("implies y=2x-3", "implies y=2x+3"), ("implies", "iff"),
        (final, r"The equation of the line is \boxed{2x-y=4}."),
        ("2x-y=-3", "2x-y=3"), ("2x-y=-3", "(2x-y+3)^2=0"),
        ("2x-y=-3", "2x-y=-3=0"), (target, "If the point lies on a ray, "+target),
    ]:
        assert v.verify(key, text.replace(old, new)).equivalent is None, (old, new)
    for claim in [r"For \(x>0\).", "Part (ii).", "Only in one quadrant.", "Answer: 4.",
                  r"An alternative is \(2x-y=3\).", "Discard this.", "Final: 42.",
                  r"Assume \(a=b\).", r"\(y=2x+3\)", "This calculation is wrong."]:
        assert v.verify(key, text.replace(check, claim)).equivalent is None, claim


@settings(max_examples=50, derandomize=True, deadline=None)
@given(st.integers(-10, 10).filter(bool), st.integers(1, 10), st.integers(-9, 9),
       st.integers(-9, 9), st.booleans())
def test_line_through_integer_point(a, b, x, y, perpendicular):
    direction = "perpendicular" if perpendicular else "parallel"
    u, w = (-b, a) if perpendicular else (a, b)
    given = f"{a}x{b:+}y={a*x+b*y+1}"
    key = f"{u}x{w:+}y={u*x+w*y}"
    step = f"{2*w}y{2*u:+}x={2*(u*x+w*y)}"
    intro = rf"To find the equation of the line that passes through the point ({x}, {y}) and is {direction} to the line \({given}\):"
    text = "\n".join((intro, rf"Use the point-slope form: \[{step}\]",
                      rf"The equation of the line is \boxed{{{key}}}."))
    v = Verifier(completion=True)
    assert v.verify(key, text).equivalent is True
    assert v.verify(key, text.replace(step, step+"+1")).equivalent is None
    assert v.verify(key, text.replace(f"({x}, {y})", f"({x+1}, {y})")).equivalent is None


def test_construction_repetitions_share_limits_and_offsets():
    intro = "<think>π</think>\n" + r"To find the equation of the line passing through point (1,1) and parallel to the line \(x+y=3\):"
    setup = r"Rewrite the given line \(x+y=3\)."
    step = r"Use the point-slope form: \[x+y=2\]"
    key = "x+y=2"
    final = r"The equation of the line is \boxed{x+y=2}."
    text = "\n".join((intro, setup, step, final))
    for count, at in [(9, text.index("x+y=3")), (14, text.rindex("x+y=3")), (19, text.index(key))]:
        result = Verifier(completion=True, tokens=count).verify(key, text)
        assert (result.status, result.side, result.offset) == (
            "resource_limit_exceeded", "actual", len(text[:at].encode()))
    v = Verifier(completion=True, tokens=20)
    assert v.verify(key, text).equivalent is True
    step = "Use the point-slope form: "
    for n in [15, 16]:
        chain = r"\[" + r" \implies ".join([key]*n) + r"\]"
        result = Verifier(completion=True).verify(key, "\n".join((intro, step+chain, final)))
        assert result.equivalent is (True if n == 15 else None)


def test_plane_does_not_depend_on_which_coordinate_is_isolated():
    forms = ["x+z-y=0", "x=y-z", "y=x+z", "z=y-x"]
    for key in forms:
        ref = Verifier(completion=True).prepare(key)
        for form in forms:
            assert ref.verify(rf"The equation of the plane is \boxed{{{form}}}.").equivalent is True
        for other in ["y=x-z", "z=y-x+1", "z=y*x", "y=x+z-z", "z=y/x"]:
            assert ref.verify(other).equivalent is None


@settings(max_examples=44, derandomize=True, deadline=None)
@given(st.lists(st.integers(-7, 7).filter(bool), min_size=4, max_size=4), st.integers(-12, 12))
def test_automatic_plane_requires_proportional_residuals(coefficients, d):
    a, b, c, scale = coefficients
    key = f"{a}x{b:+}y{c:+}z={d}"
    other = f"{scale*d}={scale*c}z{scale*b:+}y{scale*a:+}x"
    grade = Verifier().prepare(key)
    assert grade.verify(other).equivalent is True
    assert grade.verify(other + "+1").equivalent is None
    assert grade.verify(other.replace("z", "y")).equivalent is None
    assert Verifier(variables="x,y,z").verify(key, other + "+1").equivalent is False


def test_plane_completion_scope_and_shared_budget():
    v = Verifier(completion=True)
    key = "x+y-z=4"
    final = r"Thus, the equation of the plane is \(\boxed{2x+2y-2z=8}\)."
    assert v.verify(key, final).equivalent is True
    assert v.verify(key, "Substituting:\n\\[x+y=z+4\\]\n" + final).equivalent is True
    for head in ["For z>0.", "An alternative.", "Answer: x+y-z=3.", "x+y=z+2.",
                 "Only one part.", "If the point is real.", r"\[x+y=z+3\]"]:
        assert v.verify(key, head + "\n" + final).equivalent is None
    for expression in ["x+y+z-z=4", "x+y+z^2=4", "x+y+z=4=0", "x+y+z/w=4"]:
        assert v.verify(expression, expression).equivalent is None
    limited = Verifier(completion=True, tokens=10)
    res = limited.verify(key, "\\[x+y=z+4\\]\n" + r"The equation of the plane is \boxed{x+y-z=4}.")
    assert (res.side, res.status) == ("actual", "resource_limit_exceeded")
    circle = r"The equation of the circle is \boxed{x^2+y^2=4}."
    assert v.verify("x^2+y^2=4", "The radius is 2.\n" + circle).equivalent is True
    assert v.verify("x^2+y^2=4", "x^2+y^2=1.\n" + circle).equivalent is None


@settings(max_examples=42, derandomize=True, deadline=None)
@given(st.integers(-8, 8).filter(bool), st.integers(-9, 9), st.integers(-12, 12))
def test_polynomial_graph_coefficients_and_vertical_translation(a, h, k):
    v = Verifier()
    key = v.prepare(f"y={a}*(x-({h}))^2+({k})")
    expanded = f"y={a}*x^2+({-2*a*h})*x+({a*h*h+k})"
    assert key.verify(expanded).equivalent is True
    assert key.verify(expanded + "+1/3").equivalent is False
    assert key.verify(expanded + "+x").equivalent is None
    assert key.verify(expanded.replace("y=", "f(x)=")).equivalent is None


def test_polynomial_graph_requires_complete_unrestricted_equation():
    v = Verifier(completion=True)
    key = "y=(x+1)^2"
    assert v.verify(key, r"The quadratic function is \boxed{y=x^2+2x+1}.").equivalent is True
    assert v.verify("y=x^3", "y=x*x*x").equivalent is True
    assert v.verify("y=x^3", "The equation of the parabola is y=x^3").equivalent is None
    for text in ["y=x^2", "y=(x+1)^3/(x+1)", "y=(x+1)^2, x>0", "x=(y+1)^2",
                 "y=(x+1)^0", "y=(x+1)^2+z", "y=(x+1)^2=0"]:
        assert v.verify(key, text).equivalent is None
    for lead in ["The equation of the line is ", "The arc is ", "For x>0:\n", "Only on this interval:\n",
                 "Answer: y=x\n", "If x is positive, ", "The equation of the ellipse is "]:
        assert v.verify(key, lead + r"\boxed{y=(x+1)^2}").equivalent is None
    assert Verifier(degree=2).verify("y=x^3", "y=x^3").status == "resource_limit_exceeded"


def test_repeated_graph_shares_budget_and_checks_both_equations():
    v = Verifier(completion=True)
    last = r"The equation of the parabola is \boxed{y=x^2}."
    display = "\\[y=x*x\\]\n"
    assert v.verify("y=x^2", display + last).equivalent is True
    assert v.verify("y=x^2+1", display + last).equivalent is False
    for bad in ["y=x*x+1", "y=x", "f(x)=x*x", "y=x^3/x", "y=x^2, x>0"]:
        assert v.verify("y=x^2", display.replace("y=x*x", bad) + last).equivalent is None
    assert v.verify("y=x^2", display + display + last).equivalent is None
    assert v.verify("y=x^2", "The quadratic function is \\(y=x*x\\).\n" + r"\[\boxed{y=x^2}\]").equivalent is True
    result = Verifier(completion=True, tokens=9).verify("y=x^2", display + last)
    assert (result.status, result.side, result.offset) == ("resource_limit_exceeded", "actual", 2)
    assert Verifier(completion=True, tokens=10).verify("y=x^2", display + last).equivalent is True


@settings(max_examples=40, derandomize=True, deadline=None)
@given(st.integers(-6, 6), st.integers(-6, 6), st.integers(1, 20),
       st.integers(-5, 5).filter(bool))
def test_worked_circles_require_every_coordinate_equation_to_agree(h, k, r, scale):
    key = f"(x-({h}))^2+(y-({k}))^2={r*r}"
    expanded = f"x^2+y^2{-2*h:+}x{-2*k:+}y={r*r-h*h-k*k}"
    scaled = f"{scale}*(x^2+y^2{-2*h:+}x{-2*k:+}y)={scale*(r*r-h*h-k*k)}"
    first = rf"Substituting gives \({expanded}\)."
    second = rf"Multiplying through gives \[{scaled}\]"
    final = rf"Thus, the standard equation of the circle is \(\boxed{{{key}}}\)."
    prepared = Verifier(completion=True).prepare(key)
    for first_eq, second_eq, last_eq, match in [
        (first, second, final, True),
        (first.replace(expanded, expanded+"+1"), second, final, None),
        (first, second.replace(scaled, scaled+"+1"), final, None),
        (first, second, final.replace(key, key+"+1"), None),
    ]:
        assert prepared.verify("\n".join((first_eq, second_eq, last_eq))).equivalent is match


def test_worked_conic_separates_a_parameter_definition_from_a_constraint():
    grade = Verifier(completion=True)
    template = r"The standard form is \((x-h)^2+(y-k)^2=r^2\), where \((h, k)\) is the center and \(r\) is the radius."
    work = r"Substituting gives \[(x-1)^2+(y+2)^2=3^2\]"
    key = "x^2+y^2-2x+4y=4"
    last = rf"Therefore, the equation of the circle is \boxed{{{key}}}."
    response = "\n".join((template, work, last))
    assert grade.verify(key, response).equivalent is True
    assert grade.verify(key+"+1", response).equivalent is None
    assert grade.verify(key, response.replace(work, "")).equivalent is None
    assert grade.verify(key, response.replace("r^2", "r^2+1")).equivalent is None
    assert grade.verify(key, response.replace("the radius.", "the radius for x>0.")).equivalent is None
    assert grade.verify(key, response.replace("circle", "hyperbola")).equivalent is None
    assert grade.verify(key, response.replace("is the center", "is the center if x is real")).equivalent is None
    assert Verifier().verify(key, response).equivalent is None


def test_worked_equation_scope_boundaries_and_malformed_history():
    grade = Verifier(completion=True)
    for subject, key, expanded in [
        ("line", "x+y=1", "2x+2y=2"),
        ("ellipse", "x^2/4+y^2=1", "x^2+4y^2=4"),
        ("hyperbola", "y^2/4-x^2=1", "4x^2-y^2=-4"),
        ("parabola", "y^2=4x", "2y^2-8x=0"),
    ]:
        work = rf"Expanding gives \({expanded}\)."
        final = rf"Thus, the equation of the {subject} is \boxed{{{key}}}."
        text = work+"\n"+final
        assert grade.verify(key, text).equivalent is True
        assert grade.verify(key, work+" "+final).equivalent is True
        for prior in [
            "For x>0.", "If the slope is positive.", "For integers x and y.",
            "Part II.", "1. 5\n2. Find the curve.", "Assume this.", "A counterexample.",
            "Ignore this.", "I withdraw this.", "Disregard this equation.",
            "Thus, **Answer**: 3.", "The result was 4.", "Only the upper branch.",
            "The arc is bounded.", "Where x is fixed.", "As long as x is zero.",
            r"In \(\mathbb{Z}^2\).", r"Given \(x+y=2\).", "x+y=2.", r"\[x+y=2",
            r"Given \(x+y\) equals 2.", r"Separate \(x+y\) \(=2\).",
            r"Using \(\frac{1}{x}=y\).", r"One more \(\boxed{3}\).",
        ]:
            assert grade.verify(key, prior+"\n"+text).equivalent is None, prior
        for malformed in [work.replace(r"\)", r"\]"), work.replace("gives ", "gives 2 * "),
                          work.replace(r"\(", r"\(\["), work.replace("=", "==")]:
            assert grade.verify(key, malformed+"\n"+final).equivalent is None


def test_worked_equation_shares_tokens_and_preserves_utf8_positions():
    text = "<think>π</think>\n" + r"Expanding gives \(x+y=1\)." + "\n" + r"Simplifying gives \[y+x=1\]" + "\n" + r"The final answer is \boxed{x+y=1}."
    key = "x+y=1"
    assert Verifier(completion=True, tokens=15).verify(key, text).equivalent is True
    fault = Verifier(completion=True, tokens=14).verify(key, text)
    assert (fault.status, fault.side, fault.offset) == (
        "resource_limit_exceeded", "actual", text.encode().index(b"y+x"))
    many = (r"Expanding gives \(x+y=1\)." + "\n") * 9
    assert Verifier(completion=True).verify(key, many+r"The final answer is \boxed{x+y=1}.").equivalent is None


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
