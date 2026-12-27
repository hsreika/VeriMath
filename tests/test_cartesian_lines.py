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


def test_compact_cartesian_claims_and_signs():
    v = Verifier(completion=True)
    key = "2x-y=4"
    end = r"The equation of the line is \boxed{y=2x-4}."
    for good, wrong in [
        ("Slope m=2", "Slope m=7"),
        (r"The slope \(m\) is 2", r"The slope \(m\) is 2=7"),
        ("The slope of this line=2", "The slope of this line=1/0"),
        ("The required line has gradient 2", "The required line has gradient 7"),
        ("-  X-Intercept=2", "-  X-Intercept=7"),
        ("Y intercept of the line: -4", "Y intercept of the line: 4"),
        ("This graph is 2x-y=4", "This graph is x-y=7"),
        ("- y+2x=4", "- y=2x-4"),
        ("- sqrt(4)+2x-y=2", "- sqrt(4)+2x-y=6"),
    ]:
        assert v.verify(key, good + ".\n" + end).equivalent is True, good
        conflict = wrong + ".\n" + end
        assert v.verify(key, conflict).equivalent is None, wrong
        assert v.verify("x+y=7", conflict).equivalent is None, wrong


def test_claims_with_both_equation_and_property_require_both():
    v = Verifier(completion=True)
    key = "2x-y=4"
    end = r"The equation of the line is \boxed{y=2x-4}."
    for template in [
        r"The line \(y=2x-4\) passes through the point \((2,0)\).",
        r"The slope of the line \(y=2x-4\) is \(2\).",
    ]:
        text = template + "\n" + end
        assert v.verify(key, text).equivalent is True
        assert v.verify(key, text.replace("2x-4", "2x+4", 1)).equivalent is None
        assert v.verify(key, text.replace("(2", "(3")).equivalent is None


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
    # Check both roles independently, even for a negative slope.
    source = Fraction(-a, b)
    slope = Fraction(-u, w)
    given_claim = rf"The slope \(m_1\) of the given line is \({source}\)."
    target_claim = rf"The slope of the required line is \({slope}\)."
    for claim, actual in [(given_claim, source), (target_claim, slope)]:
        reply = text.replace(intro, intro + "\n" + claim)
        assert v.verify(key, reply).equivalent is True
        changed = claim.replace(rf"\({actual}\)", rf"\({actual + 1}\)")
        assert v.verify(key, reply.replace(claim, changed)).equivalent is None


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


def test_cartesian_completion_checks_the_named_real_locus():
    for grade in (Verifier(completion=True), Verifier(variables="y,x", completion=True)):
        for expected, equation in [
            ("line", "2*x+y=4"),
            ("circle", "(x-1)^2+(y+2)^2=9"),
            ("ellipse", "5*x^2+6*x*y+5*y^2=4"),
            ("hyperbola", "x*y=1"),
            ("parabola", "(x+y)^2=x-y"),
        ]:
            for label in ("line", "circle", "ellipse", "hyperbola", "parabola"):
                response = rf"The equation of the {label} is \boxed{{{equation}}}"
                ok = expected == label or (expected, label) == ("circle", "ellipse")
                assert grade.verify(equation, response).equivalent is (True if ok else None)
        for claimed, equation in [
            ("circle", "x^2+y^2=0"),
            ("circle", "(x-1)^2+(y+3)^2=-1"),
            ("ellipse", "x^2+2*y^2=-1"),
            ("hyperbola", "x^2-y^2=0"),
            ("parabola", "(x+y)^2=1"),
            ("line", "(x+y-1)^2=0"),
            ("circle", "x^2*y^2=1"),
        ]:
            prepared = grade.prepare(equation)
            assert prepared.verify(rf"\boxed{{{equation}}}").equivalent is True
            label = f"The EQUATION of the {claimed} Is"
            assert prepared.verify(label + rf": \boxed{{{equation}}}").equivalent is None


def test_circle_properties_must_match_the_submitted_equation():
    for grade in (Verifier(completion=True), Verifier(variables="x,y", completion=True)):
        key = "x^2+y^2-2*x+4*y=0"
        expected = grade.prepare(key)
        box = r"The equation of the circle is \boxed{(x-1)^2+(y+2)^2=5}."
        for good in [
            "The center is (1,-2).",
            r"The radius is \(\sqrt{5}\).",
            r"The centre is \((1,-2)\) and the radius is \(\sqrt{5}\).",
            "The radius squared is 5.",
            "The diameter is 2*sqrt(5).",
            "The circle passes through (0,0).",
        ]:
            assert expected.verify(good + "\n" + box).equivalent is True
        for bad in [
            "The center is (1,2).",
            "The radius is 5.",
            "The radius is -sqrt(5).",
            "The radius squared is sqrt(5).",
            "The diameter is sqrt(5).",
            "The circle passes through (0,1).",
            "The radius is 4.\nThe radius is sqrt(5).",
            "The center is (1,-2) and the radius is 4.",
            "There is no such circle.",
        ]:
            assert expected.verify(bad + "\n" + box).equivalent is None, bad
        # A conflicting claim is checked against the submission even
        # when it happens to describe the reference.
        other = "(x-1)^2+(y+2)^2=4"
        assert grade.verify(other, "The radius is 2.\n" + box).equivalent is None


def test_cartesian_claims_across_captions_and_calculations():
    grade = Verifier(completion=True)
    key = "(x-3)^2+y^2=9"
    box = rf"The equation of the circle is \boxed{{{key}}}."
    display = "We obtain:\n" + rf"\[{key}\]" + "\n"
    for text in [
        r"The radius \(r=3\) is squared to get \(r^2=9\).",
        r"The radius \(r\) is 3, so \(r^2=3^2=9\).",
        r"The center is the intersection of the line \(x+y=3\) with the x-axis.",
        r"The center \((h,k)\) lies on the line \(2x-y=6\).",
        r"The center is (3,0). \(r^2=h^2+k^2=3^2+0^2=9\).",
        "The circle has center (3,0) and radius 3.",
    ]:
        assert grade.verify(key, text + "\n" + display + box).equivalent is True, text
    for text in [
        r"The radius \(r=4\) is squared to get \(r^2=9\).",
        r"The radius \(r\) is 3, so \(r^2=3^2=8\).",
        r"The center is the intersection of the line \(x+y=4\) with the x-axis.",
        r"The center is the intersection of the line \(y=0\) with the x-axis.",
        r"The center \((h,k)\) lies on the line \(x+y=6\).",
        r"**The radius is** 4.",
        r"R=4.",
        "The circle has center (3,0) and radius 4.",
        "The circle has center (3,1) and radius 3.",
    ]:
        assert grade.verify(key, text + "\n" + display + box).equivalent is None, text
    bad = display.replace("We obtain", "The standard form of the parabola is")
    assert grade.verify(key, bad + box).equivalent is None
    other = "(x-3)^2+y^2=4"
    via_origin = r"\(r^2=h^2+k^2=4\)." + "\n" + box.replace(key, other)
    assert grade.verify(other, via_origin).equivalent is None


def test_cartesian_claim_budget_and_source_offsets():
    key = "x^2+y^2=1"
    box = rf"The equation of the circle is \boxed{{{key}}}."
    center = "The center is (0,0).\n"
    for bounds in ({"depth": 0}, {"tokens": 13}):
        v = Verifier(completion=True, **bounds)
        assert v.verify(key, box).equivalent is True
        assert v.verify(key, center + box).status == "resource_limit_exceeded"
    assert Verifier(tokens=14, completion=True).verify(key, center + box).equivalent is True
    assert Verifier(bits=2, completion=True).verify(key, box).status == "resource_limit_exceeded"
    grade = Verifier(completion=True).prepare(key)
    assert grade.verify(center * 8 + box).equivalent is True
    assert grade.verify(center * 9 + box).equivalent is None
    text = "<think>π</think>\nThe radius is 2.\n" + box
    issue = grade.verify(text)
    assert issue.status == "inconclusive"
    assert (issue.side, issue.offset) == ("actual", text.encode().index(b"2"))
    assert grade.verify("<think>The radius is 2.</think>\n" + box).equivalent is True


def test_explicit_and_implicit_parabolas_have_the_same_geometry():
    for v in (Verifier(completion=True), Verifier(variables="x,y", completion=True)):
        for key in ("y=(x-2)^2+3", "(x-2)^2=y-3"):
            box = rf"The equation of the parabola is \boxed{{{key}}}."
            for claim, expected in [
                ("The vertex is (2,3).", True),
                ("The parabola passes through (3,4).", True),
                ("The vertex is (3,4).", None),
                ("The center is (2,3).", None),
                ("The parabola passes through (3,2).", None),
                ("There is no such parabola.", None),
            ]:
                assert v.verify(key, claim + "\n" + box).equivalent is expected, (claim, key)
        line = r"The line passes through (0,3)." + "\n" + r"The equation of the line is \boxed{x+y=1}"
        assert v.verify("x+y=1", line).equivalent is None


@settings(max_examples=26, derandomize=True, deadline=None)
@given(st.integers(-8, 8), st.integers(-8, 8), st.integers(1, 5), st.integers(1, 5))
def test_conics_by_rotating_and_translating_standard_forms(h, k, a, b):
    # These coordinates are perpendicular and have equal scale. The
    # reference type and vertex follow from construction.
    u = f"({a}*(x-({h}))+{b}*(y-({k})))"
    v = f"({a}*(y-({k}))-{b}*(x-({h})))"
    grade = Verifier(completion=True)
    for lhs, rhs, name in [
        (f"{u}^2+3*{v}^2", "7", "ellipse"),
        (f"{u}^2-3*{v}^2", "7", "hyperbola"),
        (f"{u}^2", v, "parabola"),
    ]:
        prepared = grade.prepare(f"{lhs}={rhs}")
        box = rf"The equation of the {name} is \boxed{{-2*({lhs})=-2*{rhs}}}."
        role = "vertex" if name == "parabola" else "center"
        assert prepared.verify(f"The {role} is ({h},{k}).\n" + box).equivalent is True
        assert prepared.verify(f"The {role} is ({h},{k+1}).\n" + box).equivalent is None
        assert prepared.verify(box.replace(name, "circle")).equivalent is None


def test_circumcircle_vertices_and_separate_given_circle():
    v = Verifier(completion=True)
    key = "x^2+y^2=1"
    caption = "The equation of the circumscribed circle is:\n"
    repeat = caption + rf"\[{key}\]" + "\n" + rf"\[\boxed{{{key}}}\]"
    adjacent = caption + rf"\[{key}\]" + rf"\boxed{{{key}}}"
    assert v.verify(key, adjacent).equivalent is None
    assert v.verify(key, "Vertex: (0,1).\n" + repeat).equivalent is True
    assert v.verify(key, "Vertex: (0,2).\n" + repeat).equivalent is None
    assert v.verify(key, "The circumcenter is (1,2).\n" + repeat).equivalent is None
    evidence = "We find the center of the given circle first.\n"
    evidence += "The center of the circle is (2,0) and the radius is 3.\n"
    ellipse = "3*x^2+4*y^2=48"
    final = rf"The equation of the ellipse is \boxed{{{ellipse}}}."
    assert v.verify(ellipse, evidence + final).equivalent is True
    conflict = evidence + "The center of the ellipse is (2,0).\n"
    assert v.verify(ellipse, conflict + final).equivalent is None


def test_repeated_conic_display_cannot_override_a_declared_result():
    key = "x^2+y^2=1"
    v = Verifier(completion=True).prepare(key)
    tail = "\nWe obtain:\n" + rf"\[{key}\]" + "\n" + rf"The equation of the circle is \boxed{{{key}}}."
    for declaration in [
        "The final equation is ", "The circle is ", "The result is ", "We conclude that ",
        "The final equation is:\n", "The circle has equation ", "We found ",
    ]:
        assert v.verify(declaration + r"\(2*x^2+2*y^2=2\)." + tail).equivalent is True
        for earlier in [r"\(x^2+y^2=4\)", "x^2+y^2=4", r"\[x^2+y^2=4\]"]:
            assert v.verify(declaration + earlier + "." + tail).equivalent is None
    conflict = "<think>π</think>\nThe final equation is " + r"\(x^2+y^2=9\)." + tail
    result = v.verify(conflict)
    assert result.status == "inconclusive"
    assert (result.side, result.offset) == ("actual", conflict.encode().index(b"x^2"))
    # The mandatory display and earlier declaration both consume tokens.
    two = "The circle is " + rf"\({key}\)." + tail
    assert Verifier(completion=True, tokens=26).verify(key, two).status == "resource_limit_exceeded"
    assert Verifier(completion=True, tokens=27).verify(key, two).equivalent is True


def test_all_equations_in_a_cartesian_derivation_must_agree():
    key = "x^2+y^2=1"
    answer = rf"The equation of the circle is \boxed{{{key}}}."
    grade = Verifier(completion=True).prepare(key)
    for arrow in (r"\implies", r"\Rightarrow", r"\Longrightarrow"):
        good = f"x^2+y^2-1=0 {arrow} 2*x^2+2*y^2=2 {arrow} {key}"
        for intro, left, right in [("We obtain:\n", r"\[", r"\]"), ("Expanding gives ", r"\(", r"\).")]:
            text = intro + left + good + right + "\n" + answer
            assert grade.verify(text).equivalent is True
            assert grade.verify(text.replace("=2 ", "=4 ")).equivalent is None
    for bad in [
        r"x^2+y^2=1\implies",
        r"\implies x^2+y^2=1",
        r"x^2+y^2=1\impliesx^2+y^2=1",
        r"x^2+y^2=1 \implies x=1",
        r"x^2+y^2=1 \implies x^2+y^2=1, x>0",
        r" \implies ".join([key] * 9),
    ]:
        assert grade.verify("We obtain:\n" + rf"\[{bad}\]" + "\n" + answer).equivalent is None


def test_parameterized_conic_calculations_require_an_independent_square():
    key = "x^2/18-y^2/8=1"
    grade = Verifier(completion=True).prepare(key)
    tail = "\nWe obtain:\n" + rf"\[{key}\]" + "\n" + rf"The equation of the hyperbola is \boxed{{{key}}}."
    symbolic = r"\frac{x^2}{a^2}-\frac{9y^2}{4a^2}=1"

    def response(claim=symbolic, binding=r"\(a^2=18\)."):
        return rf"We get \({claim}\)." + "\n" + binding + tail

    assert grade.verify(response()).equivalent is True
    assert grade.verify(response(binding=r"\[a^{2}=18\]")).equivalent is True
    assert grade.verify(response(symbolic.replace("a^2", "b^2"), r"\(b^2=18\).")).equivalent is True
    for binding in ("", r"\(a^2=0\).", r"\(a^2=8\).", r"\(a^2=18\). \(a^2=8\).", r"\(a=3\). \(a^2=18\)."):
        assert grade.verify(response(binding=binding)).equivalent is None
    for wrong in [
        symbolic.replace("9y", "8y"),
        symbolic.replace("x^2", "x^3/x"),
        symbolic.replace("a^2", "a"),
        symbolic.replace("x^2", "x^2+0/x"),
        symbolic.replace("x^2", "x^2+0/(a^2-18)"),
    ]:
        assert grade.verify(response(wrong)).equivalent is None
    # The key cannot supply a missing parameter or make a free variable disappear.
    assert grade.verify(rf"The equation of the hyperbola is \boxed{{{symbolic}}}.").equivalent is None


def test_perpendicular_bisector_bullets_must_contain_the_circumcenter():
    key = "(x-2)^2+y^2=26"
    v = Verifier(completion=True).prepare(key)
    work = "1. **Perpendicular bisector of AB:**\n- Midpoint of AB: (0,2)\n"
    work += r"- Equation: \(y=-x+2\)" + "\n"
    repeat = "The equation of the circumscribed circle is:\n" + rf"\[{key}\]" + "\n" + rf"\[\boxed{{{key}}}\]"
    assert v.verify(work + repeat).equivalent is True
    assert v.verify(work.replace("x+2", "x+3") + repeat).equivalent is None
    assert v.verify(work.replace("Equation:", "The final equation is") + repeat).equivalent is None


def test_short_result_words_and_delimiters_remain_part_of_the_history():
    grade = Verifier(completion=True)
    tail = "\n" + r"The equation of the line is \boxed{y=x-2}."
    for intro in ["So, we get ", "π. So, we get ", ""]:
        valid = intro + r"\(x-y=2\)." + tail
        assert grade.verify("x-y=2", valid).equivalent is True
        conflict = valid.replace("x-y=2", "x-y=3")
        result = grade.verify("x-y=2", conflict)
        assert (result.status, result.side) == ("inconclusive", "actual")
        assert result.offset == conflict.encode().index(b"x-y=3")
    for word in ["can't", "can’t"]:
        assert grade.verify("x-y=2", f"We {word} use this." + tail).equivalent is None


def test_reported_equations_keep_the_first_claim_and_its_source_offset():
    grade = Verifier(completion=True)
    tail = "\n" + r"The equation of the line is \boxed{y=x-2}."
    for lead in [
        "I got", "We found", "I have obtained", "We can conclude that",
        "Our result is", "My line is", "**We get**", "**I got:**",
    ]:
        text = "π. " + lead + r" \(x-y=2\)." + tail
        assert grade.verify("x-y=2", text).equivalent is True
        assert grade.verify("y=x-3", text).equivalent is False
        conflict = text.replace("x-y=2", "x-y=3")
        for key in ("x-y=2", "x-y=3"):
            result = grade.prepare(key).verify(conflict)
            assert (result.status, result.side) == ("inconclusive", "actual")
            assert result.offset == conflict.encode().index(b"x-y=3")

    for prior in [
        "y=0, I derived y=x-2.", "2*x+3*y=4 and we derived y=x-2.",
        r"\(y=0\), we get \(x-y=2\).", "y=0, we derived the slope is 1.",
        "y=0, we derived the line passes through (2,0).", "My line was y=0.",
        r"From \(x=1\), I obtained \(x-y=3\).", r"I got **\(x-y=2\).",
    ]:
        assert grade.verify("x-y=2", prior + tail).equivalent is None
    for prior in [
        "The given line is y=0.", r"I got **\(x-y=2\)**.",
        r"Substituting \(x=1\) into the function gives \(y=-1\).",
    ]:
        assert grade.verify("x-y=2", prior + tail).equivalent is True
    work = "I got x-y=2.\n" * 2 + tail
    assert Verifier(completion=True, tokens=15).verify("x-y=2", work).equivalent is True
    assert Verifier(completion=True, tokens=14).verify("x-y=2", work).status == "resource_limit_exceeded"


def test_result_verbs_inside_a_clause_cannot_hide_a_conflict():
    key = "x^2+y^2=1"
    grade = Verifier(completion=True).prepare(key)
    tail = "\nWe obtain:\n" + rf"\[{key}\]" + "\n" + rf"The equation of the circle is \boxed{{{key}}}."
    for lead in [
        "Applying the formula we obtain", "From this we get", "First I found",
        "After simplifying we have", "Rearranging gives", "This leads to",
        "We then obtain", "Finally we see that", "After expansion the equation becomes",
        "I get", "I got", "π. I GET", "So, I got",
    ]:
        assert grade.verify(lead + r" \(2*x^2+2*y^2=2\)." + tail).equivalent is True
        assert grade.verify(lead + r" \(x^2+y^2=4\)." + tail).equivalent is None
    for lead in ["Equation of circle C:", "The new equation is", "The circle C is", "Now our circle has the equation"]:
        assert grade.verify(lead + r" \(x^2+y^2=4\)." + tail).equivalent is None
    assert grade.verify(r"We get \(x^2+y^2=4\), we get \(x^2+y^2=1\)." + tail).equivalent is None
    for prior in [
        "I retracted this.", "I haven't verified this.", "We didn’t verify this.",
        "I suspected this.", "This was invalidated.", "This is an approximation.",
        r"**I got** \(x^2+y^2=4\).", "y=0, I derived x^2+y^2=1.",
        r"x^2+y^2=4, **We found** \(x^2+y^2=1\).",
    ]:
        assert grade.verify(prior + tail).equivalent is None
    # A stated input equation can describe another object in the construction.
    assert grade.verify(r"The given ellipse is \(x^2+4*y^2=4\)." + tail).equivalent is True


def test_a_repeated_cartesian_equation_can_simplify_one_exact_scalar_level():
    key = "x^2+y^2=20"
    prep = Verifier(completion=True).prepare(key)
    final = rf"The equation of the circle is \boxed{{{key}}}."

    def response(rhs):
        return "We obtain:\n" + rf"\[x^2+y^2={rhs}\]" + "\n" + final

    good = r"(2\sqrt{5})^2=4*5=20"
    assert prep.verify(response(good)).equivalent is True
    chain = response(good + r" \implies 2*x^2+2*y^2=40")
    for options in ({}, {"variables": "x,y"}, {"variables": "y,x"}):
        v = Verifier(completion=True, **options)
        assert v.verify(key, chain).equivalent is True
        assert v.verify(key, chain.replace("=40", "=41")).equivalent is None
        assert v.verify(key, chain.replace("4*5", "4*6")).equivalent is None
        # Only an explicitly declared plane proves the two circles differ.
        want = False if options else None
        assert v.verify("x^2+y^2=21", chain).equivalent is want
    for bad in [
        "21=20", "20=19=20", "20=21", "20==20", "20=20=20, x>0", "20=20=20 or 21",
        "20=x/x*20", "20=20+0/y", "20=0/0", "20=x^2+y^2", "20=20.0000000001", "20=",
        "20" + "=20" * 8,
    ]:
        assert prep.verify(response(bad)).equivalent is None, bad
    assert Verifier().verify(key, f"{key}=20").equivalent is None
    assert prep.verify(rf"\boxed{{{key}=20}}").equivalent is None
