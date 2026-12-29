"""A choice declaration following a calculation, and conflicting declarations in prose."""
import pytest
from hypothesis import given, settings, strategies as st

from verimath import Verifier
from verimath.trl import make_reward


@pytest.mark.parametrize("labels", ["ACX", "ABCEFG", "ABCDEFG", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"])
def test_prior_choice_may_even_be_outside_the_rubric(labels):
    v = Verifier(choices=labels, completion=True)
    end = "\n" + r"Final answer: \boxed{C}."
    assert v.verify("C", "Work." + end).equivalent is True
    assert v.verify("A", "Work." + end).equivalent is False
    for earlier in ["I choose Z.", "I choose **Z**.", r"We picked option \(\mathrm{B}\)."]:
        result = v.verify("C", "π. " + earlier + end)
        assert result.equivalent is None
        assert result.message == "multiple final answer declarations"


@pytest.mark.parametrize("size", [255, 256, 257])
def test_choice_history_keeps_the_entire_mixed_case_declaration(size):
    v = Verifier(choices="ABCD", completion=True)
    point = r"Point \(A\) is fixed."
    claim = "\n" + r"The perimeter is 16. The correct answer is \(\boxed{C}\)."
    start = "We evaluated π. "
    work = start + "x" * (size - len((start + "\n" + point).encode())) + "\n" + point
    assert v.verify("C", work + claim).equivalent is True
    assert v.verify("A", work + claim).equivalent is False
    for text in ["NOT MY result.\n", "A possible ANSWER.\n", "PArt II:\n"]:
        assert v.verify("C", text + work + claim).equivalent is None


@pytest.mark.parametrize("name,subject", [
    ("value of the algebraic expression", "x+1"),
    ("value of the real number", "x"),
    ("value of the parameter", "t"),
    ("value of the constant", "k"),
    ("index", "n"), ("sum", "S_3"), ("sum of", "a+b"),
    ("product", "ab"), ("result of", "x-y"),
])
def test_named_calculation_requires_the_whole_field(name, subject):
    v = Verifier(choices="ABC", completion=True)
    work = rf"\[{subject}=5\]" + "\n"
    end = rf"Thus, the {name} \({subject}\) is \(\boxed{{C}}\)."
    assert v.verify("C", work + end).equivalent is True
    assert v.verify("A", work + end).equivalent is False
    for changed in [end, work.replace(subject, "q") + end, work + end.replace(name, "possible " + name),
                    rf"\[{subject}=4\]" + "\n" + work + end, work + end + " or B."]:
        assert v.verify("C", changed).equivalent is None
    noun = name.removeprefix("value of the ").removesuffix(" of")
    for subject_name in [noun, noun + " of the terms"]:
        assert v.verify("C", f"The {subject_name} is 3.\n" + work + end).equivalent is None


@pytest.mark.parametrize("facts", [
    "We know the following:\n1. " + r"\(x+y=7\)" + "\n2. " + r"\(x-y=3\)",
    "We know the following conditions:\n- " + r"\(x+y=7\)" + "\n- " + r"\(x-y=3\)",
    r"We know the following conditions: \(x+y=7\) and \(x-y=3\).",
    "Given the system of equations:\n" + r"\[\begin{cases}x+y=7\\x-y=3\end{cases}\]",
])
def test_choice_after_two_math_givens(facts):
    v = Verifier(choices="ABC", completion=True)
    end = "\n\nAdding the equations:\n" + r"\[x=5\]" + "\n" + r"The value of \(x\) is \(\boxed{B}\)."
    assert v.verify("B", facts + end).equivalent is True
    assert v.verify("C", facts + end).equivalent is False
    assert v.verify("B", facts.replace("x-y=3", "x+y=3") + end).equivalent is None
    for equation in ["x=9", "y=x", "(x)=9", "x-y<3", "x-y=3=4", "B=4", "x-y", "2", ""]:
        for target in ["x+y=7", "x-y=3"]:
            assert v.verify("B", facts.replace(target, equation) + end).equivalent is None
    for intro in ["If true.", "The following answer is incorrect.", "Other cases.", "Option A is correct."]:
        assert v.verify("B", intro + "\n" + facts + end).equivalent is None
    for bad, suffix in [("if ", " then"), ("unless ", " is true.")]:
        assert v.verify("B", bad + facts + suffix + end).equivalent is None


@pytest.mark.parametrize("subject,spelling", [
    ("x", "(x)"), ("x", r"\left(x\right)"), ("x", r"x\,"),
    ("x+y", "{x+y}"), ("x+y", r"\quad x + y \quad"),
    ("a_3", "a_{3}"), ("a_{2}", "a_2"), ("f(2)", "(f(2))"),
])
def test_earlier_assignment_cannot_hide_behind_layout_or_reversal(subject, spelling):
    v = Verifier(choices="ABC", completion=True)
    claim = rf"The value of \({subject}\) is \(\boxed{{C}}\)."
    text = rf"\[{subject}=5\]" + "\n" + claim
    assert v.verify("C", text).equivalent is True
    assert v.verify("B", text).equivalent is False
    for early in [rf"\[{spelling}=7\]", rf"\(7={spelling}\)", rf"$ {spelling} = 7 $",
                  rf"\(3+4={subject}\)", rf"\({spelling}\) equals 7."]:
        assert v.verify("C", early + "\n" + text).equivalent is None
    # Ambiguity can veto a claim, but layout cannot supply the positive
    # evidence that the two expressions have exactly the same structure.
    assert v.verify("C", rf"\[{spelling}=5\]" + "\n" + claim).equivalent is None
    assert v.verify("C", rf"\[2+3={subject}\]" + "\n" + text).equivalent is True
    assert v.verify("C", rf"\[{spelling}=4+1=5\]" + "\n" + text).equivalent is True
    assert v.verify("C", rf"\[{spelling}=4+2=5\]" + "\n" + text).equivalent is None


def test_condition_on_a_function_definition_must_end_before_the_requested_value():
    v = Verifier(choices="ABCD", completion=True)
    lead = r"Given an odd function, and when \(x>0\), \(f(x)=2x\), we need to find \(f(-3)\)."
    end = "\n" + r"\[f(-3)=-6\]" + "\n" + r"The value of \(f(-3)\) is \(\boxed{C}\)."
    assert v.verify("C", lead + end).equivalent is True
    assert v.verify("D", lead + end).equivalent is False
    for a, b in [("when", "only when"), ("when", "if"), ("x>0", "y>0"), ("x>0", "x=1"),
                 ("f(x)", "g(x)"), ("f(-3)", "f(-4)"), ("2x", "2x+"), ("we need to find", "suppose"),
                 ("2x", "2x=7"), ("2x", "3"), ("2x", "2X"), ("x>0", "x>0 or x<0")]:
        assert v.verify("C", lead.replace(a, b) + end).equivalent is None
    for edit in ["When x is negative:", "Only if this is correct.", "Case 3:", "Part II:"]:
        assert v.verify("C", lead + "\n" + edit + end).equivalent is None
    phrase = r"We use the first part of the piecewise function: \(f(x)=2x\)."
    assert v.verify("C", phrase + end).equivalent is True
    for invalid in ("first part of the problem", "second part of the answer", "part II"):
        assert v.verify("C", phrase.replace("first part of the piecewise function", invalid) + end).equivalent is None
    assert v.verify("C", phrase.replace("2x", "2x+") + end).equivalent is None


@pytest.mark.parametrize("symbol", ["x", "k", r"\lambda"])
def test_each_linear_row_must_determine_the_same_value(symbol):
    v = Verifier(choices="ABC", completion=True)
    end = "\n" + rf"The value of \({symbol}\) is \(\boxed{{B}}\)."
    first = f"5{symbol} - 2 = 2{symbol} + 8"
    second = f"3{symbol} = 10"
    last = symbol + r" = \frac{10}{3}"
    def text(rows):
        return r"\[" + r"\\".join(rows) + r"\]" + end
    answer = text([first, second, last])
    assert v.verify("B", answer).equivalent is True
    assert v.verify("A", answer).equivalent is False
    for row in [f"{symbol}=7", "u=10", "2 = 2", "", f"{symbol}={symbol}",
                f"3{symbol}=11", f"3{symbol}=10=11", f"0{symbol}=0", f"{symbol}^2=4",
                f"1000000000{symbol}=8", "+".join([symbol]*9) + "=30"]:
        assert v.verify("B", text([first, row, last])).equivalent is None
        assert v.verify("B", text([row, second, last])).equivalent is None
    for arrow in [r"\implies", r"\Rightarrow", "⇒"]:
        assert v.verify("B", text([f"3{symbol}=9 {arrow} {last}"])).equivalent is None
    assert v.verify("B", text([first]*15 + [last])).equivalent is True
    assert v.verify("B", text([first]*16 + [last])).equivalent is None


@pytest.mark.parametrize("value,admits,excludes", [
    ("5", "x > 4", "x != 5"),
    ("5", r"x\ne 6", r"x\neq 5"),
    ("-4", "x ≤ -4", "-4 < x"),
    (r"\frac{5}{3}", r"1.66 < x", "x >= 1.67"),
    (r"\sqrt{8}", r"x\leq 2\sqrt{2}", r"(x)<2\sqrt{2}"),
    (r"-\sqrt{7}", r"-3 \lt x", r"-\sqrt{5} \lt x"),
    (r"\pi", "x > 0", r"x < \pi"),
])
def test_computed_choice_must_respect_earlier_literal_restrictions(value, admits, excludes):
    v = Verifier(choices="ABC", completion=True)
    end = "\n" + rf"\[x={value}\]" + "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    assert v.verify("C", rf"Given \({admits}\)." + end).equivalent is True
    assert v.verify("B", rf"Given \({admits}\)." + end).equivalent is False
    assert v.verify("C", rf"Given \({excludes}\)." + end).equivalent is None
    assert v.verify("C", rf"\[{admits}\]" + "\n" + rf"\[{excludes}\]" + end).equivalent is None
    assert v.verify("C", "The calculation failed." + end).equivalent is None


@pytest.mark.parametrize("bound,admits", [
    ("0 < x < 1", True), ("1 > x > 0", True), ("2 < x < 3", False),
    (r"0\quad<\quad x\leq\frac{1}{2}", True), ("(x > 1)", False),
    (r"\sqrt{2}-1 \leq x < 1", True), (r"0 < x < \sqrt{2}-1", False),
    (r"x \ne \sqrt{2}-1", False), ("2=x<3", False), ("x=2<3", False),
    ("x^2+2x<=1", True), ("x^2+2x<1", False), ("0<|x|<1", True),
    ("1+x<0", False), ("y<0", True), ("x/x>0", False), ("x<1/0", False),
])
def test_indirect_choice_checks_both_ends_of_earlier_restrictions(bound, admits):
    v = Verifier(choices="ABC", completion=True)
    reply = (rf"Given \({bound}\)." + "\n" + r"\[x=\sqrt{8}/2-1=\sqrt{2}-1\]"
             + "\n" + r"The value of \(x\) is \(\boxed{B}\).")
    assert v.verify("B", reply).equivalent is (True if admits else None)
    assert v.prepare("A").verify(reply).equivalent is (False if admits else None)


def test_choice_checks_remote_links_and_never_parses_a_truncated_operand():
    v = Verifier(completion=True, choices="ABC")
    end = "\n" + r"\[x=1\]" + "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    for good in ["0<x<2<3", "x>0>-1", r"x-2<x<2x+1", r"x<2<\sqrt{7}"]:
        assert v.verify("C", rf"\({good}\)." + end).equivalent is True
    spaces = " " * 513
    for bad in ["x>0>2", "2>3>x", "x=1<0", "x>0=0>1", "x<x", "x<x-1",
                r"x<2<\sqrt{2}", "x < 2" + spaces + "-4", "-4+" + spaces + "3 > x",
                "1+2=" + spaces + "x<2"]:
        assert v.verify("C", rf"\({bad}\)." + end).equivalent is None


def test_signed_fraction_and_grouped_bounds_share_the_choice_token_limit():
    reply = r"""Given \(\left(-1 < x \le 2\right)\).
\[x=-\frac{1}{2}=-\sqrt{4}/4\]
The value of \(x\) is \(\boxed{C}\)."""
    # One letter, eight tokens in the fraction, seven in the radical
    # expression and three more for the two literal bounds.
    v = Verifier(choices="ABC", completion=True, tokens=19)
    assert v.verify("C", reply).equivalent is True
    assert v.prepare("B").verify(reply).equivalent is False
    assert v.verify("C", reply.replace("{1}{2}", "{1}{0}")).equivalent is None
    assert v.verify("C", reply.replace("-1 <", "-0 <")).status == "inconclusive"
    for tokens in (15, 18):
        tight = Verifier(choices="ABC", completion=True, tokens=tokens)
        assert tight.verify("C", reply).status == "resource_limit_exceeded"


def test_reduced_bounds_need_agreement_in_both_directions():
    v = Verifier(completion=True, choices="ABC")
    end = "\n" + r"\[f(5)=15+1=16\]" + "\n" + r"The value of \(f(5)\) is \(\boxed{C}\)."
    for bound in [r"f(5)\le 2 \cdot 8 = 16", "16=2*8 >= f(5)", "16 <= f(5) <= 16"]:
        assert v.verify("C", rf"\({bound}\)." + end).equivalent is True
        assert v.verify("A", rf"\({bound}\)." + end).equivalent is False
    for bad in [r"f(5)\le 2 \cdot 9 = 16", "18=2*8 >= f(5)", "f(5) < 1/0 = 18"]:
        assert v.verify("C", rf"\({bad}\)." + end).equivalent is None
    # A colon introducing a second display does not compare n to f(5).
    prior = r"For \(n=5\): \(f(5)=f(4)+3=13+3=16\)."
    assert v.verify("C", prior + end).equivalent is True


def test_choice_requires_complete_exact_steps_under_one_budget():
    end = "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    v = Verifier(choices="ABC", completion=True)
    for step in ["1/2", "2^3+1", r"\sqrt{2}-1", r"\frac{3+\sqrt{5}}{2}"]:
        assert v.verify("C", rf"\[x={step}\]" + end).equivalent is True
    for step in ["1/0", "2+2=3+2", "2--3", r"- -\sqrt{3}", r"2+\sqrt{1000000000}",
                 r"\sqrt{2}=1+1", r"1/2+3/4=0.5", r"\sqrt{2}+x", "0^-1", "2.1(6)"]:
        assert v.verify("C", rf"\[x={step}\]" + end).equivalent is None
    for start in ["We have x>2.", r"\(x\) is greater than 2.", r"\(3=x\).",
                  r"\(x>2\pi\).", r"\(x=2+\sqrt{3}\)."]:
        assert v.verify("C", start + "\n" + r"\[x=1/2\]" + end).equivalent is None
    reply = "Given \\(x^2+2x<=1\\).\n" + r"\[x=\sqrt{8}/2-1=\sqrt{2}-1\]" + end
    for limits in [dict(tokens=14), dict(work=8), dict(bits=2), dict(degree=1)]:
        limited = Verifier(choices="ABC", completion=True, **limits)
        assert limited.verify("C", reply).status == "resource_limit_exceeded"


@pytest.mark.parametrize("name,obj,valid,impossible", [
    ("eccentricity", "ellipse", r"\sqrt{2}-1", ["1", "-1/2", r"\sqrt{2}"]),
    ("eccentricity", "hyperbola", r"\sqrt{5}", ["-2", "0", "1", "1/2"]),
    ("volume", "cone", r"2\sqrt{2}\pi/3", ["-1", r"1-\sqrt{2}"]),
    ("radius", "circle", "1/2", [r"-\frac{1}{2}"]),
    ("slope", "line", "-1/2", ["1/0"]),
    ("common difference", "sequence", "-3", [r"\sqrt{-2}"]),
])
def test_named_evidence_depends_on_the_measurement(name, obj, valid, impossible):
    v = Verifier(completion=True, choices="ABC")
    lead = rf"We calculate the {name} \(s\) of the {obj}."
    end = rf"Thus, the {name} of the {obj} is \(\boxed{{C}}\)."

    def response(step):
        return "\n".join([lead, rf"\[s={step}\]", end])

    good = response(valid)
    assert v.verify("C", good).equivalent is True
    assert v.verify("A", good).equivalent is False
    for bad in impossible:
        assert v.verify("C", response(bad)).equivalent is None
    for other in [f"The {name}=3.", f"The {name} was 3.", f"The {name}:\n3.",
                  rf"{name} \(t\) is 3.", rf"The {name} of the {obj} \(H\) is 3.",
                  rf"The {name} of the {obj} is given by \(2+1=3\)."]:
        assert v.verify("C", other + "\n" + good).equivalent is None


@pytest.mark.parametrize("subject,calculation", [
    ("x", r"\[x = 2+3 = 5\]"),
    ("a_3", r"Thus, \(a_3 = 2 \times 4 = 8\)."),
    (r"\alpha", r"Solving for \(\alpha\):" + "\n" + r"\[\alpha=-\frac{3}{2}\]"),
    ("f(2)", r"\[ f(2) = 5.25 \]"),
    ("f'(2)", r"\[ f'(2) = 2\cdot 2 = 4 \]"),
    (r"f'\left(2\right)", r"\[f'\left(2\right)=4\]"),
    ("xy", r"\[12xy=132 \implies xy=\frac{132}{12}=11\]"),
    (r"\lg 100", r"\[\lg 100 = 2\]"),
    (r"\alpha", r"\[\alpha=\arccos(0)=\frac{\pi}{2}\]"),
])
def test_boxed_choice_after_an_independently_named_numeric_result(subject, calculation):
    text = calculation + "\n" + rf"Thus, the value of \({subject}\) is \(\boxed{{C}}\)."
    v = Verifier(completion=True, choices="ABCD")
    assert [v.verify(key, text).equivalent for key in "ABCD"] == [False, False, True, False]
    assert v.prepare("C").verify(text.replace("{C}", "{B}")).equivalent is False
    assert v.verify("C", "<think>Example B</think>\n" + text).equivalent is True
    for prefix in ["C = 5.", r"\(2C=10\).", "I choose B.", "The result is 3.",
                   "Under this assumption.", "Here is an example.", "Do not submit.",
                   "Possibly.", "If we suppose:", "Part II.", "This is invalid.",
                   "Answer: A.", "(ii) First step.", "I retract the calculation.",
                   "Skip this calculation.", "My work was withdrawn.", "A draft.",
                   "For comparison only.", "I changed my mind.", "Estimated result.",
                   "This calculation was discarded.",
                   rf"\({subject}\) has value 87.", rf"\({subject}\) has the value 81.",
                   "Consider the following.", "My guess:", rf"\[{subject}=7\]"]:
        assert v.verify("C", prefix + "\n" + text).equivalent is None, prefix
    for replacement in ["Z", "c", "C or D", "C,D", "3", "2C"]:
        assert v.verify("C", text.replace("{C}", "{" + replacement + "}")).equivalent is None
    for extra in [" if x>0.", " or D", "\n" + r"\boxed{D}", " is wrong.", " + 2"]:
        assert v.verify("C", text + extra).equivalent is None
    assert Verifier(choices="ABCD").verify("C", text).equivalent is None
    assert Verifier(completion=True).verify("C", text).equivalent is None
    for kwargs in [dict(tokens=0), dict(input_bytes=16), dict(work=0)]:
        assert Verifier(choices="ABCD", completion=True, **kwargs).verify("C", text).status == "resource_limit_exceeded"


@pytest.mark.parametrize("calculation", [
    "", r"\[y=4\]", r"\[x=C\]", r"\[x=D+1=4\]", r"\[x=3=4\]",
    r"\[x=3, y=4\]", r"\[x=1/0=4\]", r"\[x=3+=4\]", r"\[x=1\text{ or }2=4\]",
    r"\[x=\frac{1}{0}\]", r"\[x=1\div 0=4\]", r"\[x=4\)", r"\[x\approx4\]",
    r"\[x=4\] or", r"Do not use \[x=4\]", r"2 * \[x=4\]", r"Example: \[x=4\]",
    r"\[x=4\] and \[y=4\]", r"\(x=4\) when x is positive.",
])
def test_quantity_alone_or_an_ambiguous_calculation_is_not_a_selection(calculation):
    text = calculation + "\n" + r"Thus, the value of \(x\) is \(\boxed{C}\)."
    v = Verifier(completion=True, choices="ABCD")
    assert v.verify("C", text).equivalent is None
    assert v.verify("B", text).equivalent is None


@pytest.mark.parametrize(("name", "subject", "value"), [
    ("eccentricity", "ellipse", r"\frac{\sqrt{3}}{2}"),
    ("surface area", "sphere", r"4\pi"),
    ("volume", "cylinder", r"2\pi"),
    ("common difference", "sequence", "5"),
])
def test_descriptions_require_a_matching_symbol_and_object(name, subject, value):
    lead = rf"We calculate the {name} \(s\) of the {subject}."
    eq = rf"\[s = {value}\]"
    final = rf"Thus, the {name} of the {subject} is \(\boxed{{C}}\)."
    v = Verifier(choices="ABCD", completion=True)
    parts = [lead, eq, final]
    assert [v.verify(key, "\n".join(parts)).equivalent for key in "ABCD"] == [False, False, True, False]
    for bad in ["", lead.replace("s\\)", "t\\)"), lead.replace(subject, "object"),
                lead.replace(r"\(s\) ", ""), lead + " Ignore this.", "If true, " + lead,
                lead + rf" The {name} \(t\) is 8.", lead + rf" The {name} of the {subject} is 7.",
                lead + rf" The {name} of the triangle is different.", lead + r" \(s=7\)."]:
        assert v.verify("C", "\n".join([bad, eq, final])).equivalent is None
    assert v.verify("C", "\n".join(parts).replace("s =", "t =")).equivalent is None
    assert v.verify("C", "\n".join(parts).replace("s\\)", "A\\)").replace("s =", "A =")).equivalent is None


@pytest.mark.parametrize(("symbol", "description"), [
    ("S_{10}", "sum of the first 10 terms"), ("S_4", r"sum of the first four terms \(S_4\)"),
    ("a_2", "second term"), ("a_{13}", "13th term of the sequence"),
    ("u_3", r"third term \(u_3\)"), ("a_{21}", r"21st term, \(a_{21}\),"),
])
def test_choice_after_an_indexed_term_requires_the_matching_index(symbol, description):
    v = Verifier(choices="ABCD", completion=True)
    text = rf"\[{symbol}=2+6=8\]" + "\n" + rf"Thus, the {description} is \(\boxed{{B}}\)."
    assert [v.verify(k, text).equivalent for k in "ABCD"] == [False, True, False, False]
    for other in ["other term", "13rd term", "0th term", "first term", "sum of the first 1 terms",
                  r"second term \(b_2\)", r"third term \(b_3\)", r"sum of the first four terms \(S_5\)"]:
        assert v.verify("B", text.replace(description, other)).equivalent is None
    for replacement in ["a_0", "b_2", "S_10", "S_{010}", "a_{10000}", "a_2 + 0", "a_{-2}"]:
        assert v.verify("B", text.replace(symbol + "=", replacement + "=")).equivalent is None
    for lead in ["Earlier answer: C.", "Part 2.", "Do not use this.", rf"\[{symbol}=11\]"]:
        assert v.verify("B", lead + "\n" + text).equivalent is None
    if symbol == "a_2":
        assert v.verify("B", r"\[a_{2}=7\]" + "\n" + text).equivalent is None
        for lead in [r"The 2nd term \(u_2\) is known.", "The second term is 4.",
                     r"The 2nd term of the sequence is \(4\)."]:
            assert v.verify("B", lead + "\n" + text).equivalent is None
    if symbol == "S_4":
        assert v.verify("B", "The sum of the first 4 terms is 6.\n" + text).equivalent is None
        for expr in [r"\sum_{i=1}^{4} a_i", r"a_1 + a_2 + a_3 + a_4", r"a_1+a_2+\cdots+a_4"]:
            prefix = rf"Calculate the sum of the first four terms, \({expr}\)." + "\n"
            assert v.verify("B", prefix + text).equivalent is True
            assert v.verify("B", prefix.replace("4", "5") + text).equivalent is None
        for expr in ["b_4", "a_1+a_4", r"a_1+a_2+\cdots", r"\sum_{i=2}^{4} a_i"]:
            prefix = rf"Calculate the sum of the first four terms, \({expr}\)." + "\n"
            assert v.verify("B", prefix + text).equivalent is None


@pytest.mark.parametrize("value", [
    r"\frac{8}{8} = 1", r"-\frac{3}{6} = -0.5", r"\frac{-6}{9} = -\dfrac{2}{3}",
    r"\frac{999999999999999999}{999999999999999999} = 1.000",
    r"\frac{2}{4} = \frac{1}{2} = 0.5", r"0 = -0.00",
    r"\frac{4}{-8} = - \frac{1}{2}", r"\frac{ -1 } { -2 } = 0.5",
])
def test_exact_reductions_may_confirm_but_never_select_a_choice(value):
    v = Verifier(completion=True, choices="ABCD")
    x = r"\[x = " + value + r"\]" + "\n" + r"Thus, the value of \(x\) is \(\boxed{D}\)."
    assert [v.verify(k, x).equivalent for k in "ABCD"] == [False, False, False, True]
    assert v.verify("D", x.replace("{D}", "{C}")).equivalent is False
    for mismatch in [r"1 = 1.00000000000000001", r"0.333333 = \frac{1}{3}",
                     r"-\frac{1}{2} = 0.5", r"\frac{2}{3} = 0.5 = \frac{2}{3}",
                     r"\frac{7}{0} = 7", r"\frac{7}{ -00 }=7", r"7 / (0) = 7",
                     r"7 / -0.0 = 7", r"\frac{2}{-4}=0.5", r"\sqrt{-1}=1",
                     r"\frac{4} {8} = 0.6", "1" * 19 + " = " + "1" * 19]:
        assert v.verify("D", x.replace(value, mismatch)).equivalent is None


@pytest.mark.parametrize("step,value", [
    ("2^3", "8"), ("1+2*3", "7"), (r"\frac{2+7}{3}", "3"),
    (r"\sqrt{25}-1", "4"), (r"2^{(5+3)/4}", "4"), (r"4^{1-2}", "0.25"),
    (r"\sqrt{2} \cdot 2^{3 \cdot \frac{1}{2}}", "4"),
    (r"4\pi \left(\frac{\sqrt{3}}{2}\right)^2", r"3\pi"),
    (r"2 \frac{8-1}{2-1}", "14"), ("2(-3)+2", "-4"),
    ("3[5+25]", "90"), (r"\frac{7}{2}\left[2+6(-1)\right]", "-14"),
    (r"5\times [2(1)+9(2)]", "100"),
])
def test_numeric_choice_reductions_must_agree_before_comparing_labels(step, value):
    v = Verifier(choices="ABC", completion=True)
    head = "π.\n" + r"\[x="
    end = r"\]" + "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    text = head + step + "=" + value + end
    assert v.verify("C", text).equivalent is True
    assert v.verify("B", text).equivalent is False
    wrong = head + step + "=0" + end
    for key in "ABC":
        result = v.verify(key, wrong)
        assert result.equivalent is None
        assert (result.side, result.offset) == ("actual", len(head.encode()))
        assert v.verify(key, head + step + "=2^3+10=" + value + end).equivalent is None


def test_bracketed_subtotals_must_be_unambiguous_and_respect_the_same_budget():
    v = Verifier(choices="ABC", completion=True)
    end = "\n" + r"The value of \(x\) is \(\boxed{B}\)."
    for equation in [
        "3[2.5+0]=7.5", "3[2.5+0]=6", "2[5]=10", "2[2,3]=10",
        "3[x+1]=6", r"3\left[1+1]=6", "3[1+1]^2=12", "3\n[1+1]=6",
        "2[1+1][2+2]=16", "2/1[2+1]=6", r"\sqrt[3]{8}=2",
    ]:
        assert v.verify("B", rf"\[x={equation}\]" + end).equivalent is None
    answer = r"\[x=3[5+25]=90\]" + end
    assert v.verify("B", r"\[x=3[30]\]" + "\n" + answer).equivalent is True
    assert v.verify("B", r"\[3[5+26]=x\]" + "\n" + answer).equivalent is None
    limited = Verifier(choices="ABC", completion=True, tokens=6)
    assert limited.verify("B", answer).status == "resource_limit_exceeded"
    assert Verifier().verify("90", "3[5+25]").equivalent is None


@pytest.mark.parametrize("earlier", [
    r"w=1,\quad 37=x", r"x=2^2+7, w=3", r"37=x;\quad y=3",
    r"x=37\tag{1}", r"\begin{aligned}x&=37\\ w&=2\end{aligned}",
    r"\begin{cases}x=37\\ w=2\end{cases}", r"w=1\implies x=31+2^2",
    r"x\,=\,37", r"\displaystyle x=37", r"x:=37", r"x:37", "x＝37",
    r"x\equiv 37", r"w=2\Rightarrow 37=x",
])
def test_alternate_layout_cannot_conceal_a_competing_choice_value(earlier):
    v = Verifier(choices="ABC", completion=True)
    answer = "\n" + r"\[x=5\]" + "\n" + r"The value of \(x\) is \(\boxed{B}\)."
    text = rf"\[{earlier}\]" + answer
    for key in "ABC":
        assert v.verify(key, text).equivalent is None
    unrelated = text.replace(earlier, earlier.replace("x", "z"))
    # A bare cases environment still leaves the branch unspecified.
    expected = None if r"\begin{cases}" in earlier else True
    assert v.verify("B", unrelated).equivalent is expected


@pytest.mark.parametrize("verb", [
    "is equal to", "was found to be", "evaluates to", "has numerical value", "yields",
])
def test_prose_numeric_assertion_cannot_be_overridden(verb):
    v = Verifier(choices="ABC", completion=True)
    ending = "\n" + r"\[x=5\]" + "\n" + r"The value of \(x\) is \(\boxed{B}\)."
    assert v.verify("B", rf"\(x\) {verb} 7." + ending).equivalent is None
    assert v.verify("B", rf"\(y\) {verb} 7." + ending).equivalent is True


def test_earlier_numeric_assignments_must_agree_in_both_directions():
    v = Verifier(choices="ABC", completion=True)
    end = "\n" + r"\[x=8\]" + "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    for form in [r"x={}", r"(x)={}", r"{}=x", r"{}=\left(x\right)"]:
        correct = r"\[" + form.format("2^3") + r"\]" + end
        assert v.verify("C", correct).equivalent is True
        assert v.verify("B", correct).equivalent is False
        for s in ["2^4", "2(5+1)", "(3)", r"\frac{12}{2+1}", "4+2+3", "1/(2-2)"]:
            assert v.verify("C", correct.replace("2^3", s)).equivalent is None
    assert v.verify("C", r"\[x=2^4=8\]" + end).equivalent is None
    assert v.verify("C", r"\[y=2^4\]" + end).equivalent is True
    repeated = "\n".join([r"\[x=2^3\]"] * 3) + end
    limited = Verifier(choices="ABC", completion=True, tokens=10)
    assert limited.verify("C", repeated).status == "resource_limit_exceeded"
    assert v.verify("C", repeated).equivalent is True


@pytest.mark.parametrize("row", [r"\[x=2^3\]", r"\[x\ne7\]", "Calculation:", "Calculation:\r"])
def test_choice_history_counts_every_marker_even_before_a_line_break(row):
    v = Verifier(choices="ABC", completion=True)
    end = r"\[x=2^3=8\]" + "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    prefix = (row + "\n") * 128
    assert v.verify("C", prefix + end).equivalent is True
    assert v.verify("A", prefix + end).equivalent is False
    assert v.verify("C", row + "\n" + prefix + end).equivalent is None
    assert v.verify("C", prefix + "x: 7.\n" + end).equivalent is None


def test_numeric_choice_work_keeps_ambiguous_notation_and_resource_limits():
    v = Verifier(choices="ABC", completion=True)
    def text(rhs):
        return rf"\[x={rhs}\]" + "\n" + r"The value of \(x\) is \(\boxed{B}\)."
    for unclear in ["1/(2-2)=0", "(2-2)^0=1", "0^{3-3}=1", "0.1(6)=0.6", "2/3(6)=4",
                    r"2\frac{1}{2}=1", r"2\frac{1+2}{4}=1.5", r"2\frac{3}{2}=3",
                    r"2^{1/0}=8", r"(-1)^{1/2}=1", r"\sqrt{2-5}=1"]:
        assert v.verify("B", text(unclear)).equivalent is None, unclear
    expression = "(80-3)*5-9+8^2=440"
    for limits, calculation in [
        ({"tokens": 4}, "2^3=8"), ({"tokens": 7}, "2^3=4^(1+0)*2=8"),
        ({"depth": 1}, "2^{(2+1)}=8"), ({"bits": 4}, "(20-8)/2=6"),
        ({"work": len(text(expression).encode()) + 8}, expression),
        ({}, "3^{999999999999}=1")
    ]:
        limited = Verifier(choices="ABC", completion=True, **limits)
        failure, good = limited.verify_batch([("B", text(calculation)), ("A", "A")])
        assert (failure.status, failure.side) == ("resource_limit_exceeded", "actual"), limits
        assert good.equivalent is True
    # The arithmetic grammar for standalone answers stays unchanged.
    for formula in ["2(3+1)", "2^{2+1}"]:
        assert Verifier().verify("8", formula).equivalent is None


@pytest.mark.parametrize("result", [
    r"\sqrt{27}=3\sqrt{3}", r"-\sqrt{8}=-2\sqrt{2}",
    r"\frac{\sqrt{20}}{2}=\sqrt{5}", r"\frac{-\sqrt{3}}{2}",
    r"\frac{3\pi}{6}=\dfrac{\pi}{2}", r"\sqrt{4}=2", r"\pi",
    r"- 2 \sqrt{3}=\frac{6\sqrt{3}}{-3}", r"\frac{-3 \pi}{-9}=\frac{\pi}{3}",
])
def test_closed_constants_in_calculations_leave_the_selected_letter_unchanged(result):
    v = Verifier(choices="ABCD", completion=True)
    sentence = r"Thus, the value of \(x\) is \(\boxed{B}\)."
    text = rf"\[x={result}\]" + "\n" + sentence
    assert [v.verify(k, text).equivalent for k in "ABCD"] == [False, True, False, False]
    assert v.verify("B", text.replace("{B}", "{C}")).equivalent is False
    assert v.verify("B", r"\[x=\sqrt{11}\]" + "\n" + text).equivalent is None
    assert v.verify("B", text.replace("x=", "y=")).equivalent is None
    assert v.verify("B", text + " if y>0").equivalent is None


@pytest.mark.parametrize("result", [
    r"\sqrt{-2}", r"\sqrt{a}", r"2\sqrt{}", r"\pm\sqrt{2}", r"\sqrt{3}+",
    r"\frac{\pi}{0}", r"\frac{\sqrt{3}}{00}", r"-\sqrt{8}=2\sqrt{2}",
    r"\sqrt{8}=2\sqrt{3}", r"\frac{\pi}{2}=\pi", r"\pi=3.14",
    r"\frac{\pi}{-2}=\frac{\pi}{2}", r"\frac{2 \sqrt{2}}{4}=\sqrt{2}",
    r"\sqrt{4}=-2", r"--\sqrt{3}", r"3\pin", r"\pi D", r"\sqrt{1000000000}",
    r"\frac{999999999\sqrt{999999999}}{999999999}=999999999.999999999",
])
def test_unclear_or_conflicting_constants_do_not_establish_a_choice(result):
    text = rf"\[x={result}\]" + "\n" + r"The value of \(x\) is \(\boxed{B}\)."
    assert Verifier(choices="ABC", completion=True).verify("B", text).equivalent is None


@pytest.mark.parametrize(("earlier", "final"), [
    (r"\(x=7\)", "7"), (r"\[x=\frac{-3}{6}\]", "-0.5"),
    (r"$x=2\sqrt{3}$", r"\sqrt{12}"), (r"\(x=\frac{\pi}{2}\)", r"\frac{2\pi}{4}"),
])
def test_a_complete_earlier_binding_can_repeat_an_exact_choice_result(earlier, final):
    v = Verifier(choices="ABCD", completion=True)
    text = rf"\[x={final}\]" + "\n" + r"The value of \(x\) is \(\boxed{D}\)."
    repeated = earlier + ".\n" + text
    assert v.verify("D", repeated).equivalent is True
    assert v.verify("B", repeated).equivalent is False
    for extra in [r"\(x=70\)", r"\(x=7=3\)", r"\[x=-2\sqrt{3}\]",
                  r"\[x=\frac{\pi}{3}\]", "Answer: D.", "Only if this holds.", "Part 2."]:
        assert v.verify("D", extra + ".\n" + repeated).equivalent is None
    assert v.verify("D", repeated.replace("x=", "x=87=", 1)).equivalent is None


@pytest.mark.parametrize(("subject", "before", "value"), [
    ("x", r"\(3 + x = 9\).", "6"), ("n", r"\[2^n = 128\]", "7"),
    ("n", r"$a_n=4$.", "3"), ("x", r"\[9 - x = 5\]", "4"),
    ("z", r"\[x + y + z = 0\]", "3"),
])
def test_assignment_history_checks_the_complete_left_side(subject, before, value):
    v = Verifier(completion=True, choices="ABCD")
    end = "\n" + rf"\[{subject}={value}\]" + "\n" + rf"The value of \({subject}\) is \boxed{{B}}."
    assert v.verify("B", before + end).equivalent is True
    assert v.verify("D", before + end).equivalent is False
    for previous in [rf"\[{subject}=11\]", rf"\(- {subject}=11\)", rf"\[+{subject}=11\]",
                     rf"1 + {subject}=11.", rf"\({subject}=11\)", rf"\(1 + {subject}=11"]:
        assert v.verify("B", previous + "\n" + before + end).equivalent is None


@pytest.mark.parametrize(("subject", "factor", "product", "value"), [
    ("x", "- ", "-7", "7"),
    ("k", r"2 \cdot ", "-1", r"-\frac{1}{2}"),
    ("f(3)", r"0.5 \times ", "3", "6"),
    ("m", r"\frac{-2}{3} \cdot ", "6", "-9"),
])
def test_scaled_bindings_require_an_exact_nonzero_factor(subject, factor, product, value):
    v = Verifier(completion=True, choices="ABCD")
    end = "\n" + rf"\[{subject}={value}\]" + "\n" + rf"The value of \({subject}\) is \boxed{{B}}."
    first = rf"\[{factor}{subject} = {product}\]"
    assert v.verify("B", first + end).equivalent is True
    assert v.verify("C", first + end).equivalent is False
    for prior in [first.replace("= ", "= 2"), first.rstrip("]\\"),
                  rf"\[0 \times {subject}=0\]", rf"\[2 \cdot{subject}=7\]",
                  rf"\[-{subject}=19\]", rf"\[2 \times {subject}=9=18\]",
                  rf"\[{subject}=11\]" + "\n" + first]:
        assert v.verify("B", prior + end).equivalent is None, prior


@pytest.mark.parametrize("arrow", [r"\implies", r"\Rightarrow", "⇒"])
def test_an_earlier_deduction_may_confirm_but_never_replace_a_solution(arrow):
    v = Verifier(completion=True, choices="ABC")
    finish = "\n" + r"\[x=2\]" + "\n" + r"Thus, the value of \(x\) is \boxed{B}."
    for step in ["4x = 8", "-x = -2", "-x = -1 - 1", "5 - x = 3", f"4x+1 = 9 {arrow} 4x=8"]:
        first = rf"\[{step} {arrow} x = \frac{{6}}{{3}}\]"
        assert v.verify("B", first + finish).equivalent is True
        assert v.verify("C", first + finish).equivalent is False
        assert v.verify("B", first.replace("{6}", "{7}") + finish).equivalent is None
    for step in ["", "x = 7", "-x = 2", "-x = -1 - 2", "+x = 5", "1/0 = 4", "other",
                 "x = 1 = 2", "3x =", f"4x = 8 {arrow} x = 3", "x = 2, y = 3"]:
        first = rf"\[{step} {arrow} x=2\]"
        assert v.verify("B", first + finish).equivalent is None, first
    head = "\n" + finish.split("\n")[-1]
    assert v.verify("B", rf"\[-x=2 {arrow} x=2\]" + head).equivalent is None


def test_intermediate_ratios_and_competing_claims_must_not_disagree():
    v = Verifier(choices="ABCD", completion=True)
    head = "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    for step, result in [("1/2", "0.5"), ("1.5 / -0.5", "-3"), ("-2/6", r"-\frac{1}{3}")]:
        x = rf"\[x={step}={result}\]" + head
        assert v.verify("C", x).equivalent is True
        assert v.verify("D", x).equivalent is False
        for previous in [r"\(x\) is 7.", r"$x$ equals 5.", r"We find \(x\) = 8.",
                         r"\[x=1/3\]", r"\[x = 7+2 = 9\]", r"\(x = 1+2 = 3 = 123\)",
                         "Correction:", "For a different question:", "Unconfirmed."]:
            assert v.verify("C", previous + "\n" + x).equivalent is None, previous
    for ratio in ["1/3=0.33", "1/0=4", "0/0=0", "-3/0.0=1", "4/5=-0.8", "1.2/0.2=0.6",
                  "10000000000000000001/10000000000000000000=1"]:
        assert v.verify("C", rf"\[x={ratio}\]" + head).equivalent is None, ratio
    for work in [r"\[x=2+3=5\]", r"\[7+x=3+9=12\]", r"\[2 x = 2+8 = 10\]",
                 r"\[\cos x = 1-2 = -1\]", r"\[S_x = 2+7 = 9\]"]:
        assert v.verify("C", work + "\n" + r"\[x=5\]" + head).equivalent is True
    for work in [r"\[x=2+3=12\]", r"\[7+x=1/3=0.33\]", r"\[x=2+3=6=5\]"]:
        assert v.verify("C", work + "\n" + r"\[x=5\]" + head).equivalent is None
    for prefix in ["“", "”", "≈", "~", '"', "?", "\x60", "π checked. $x$\u2009is 8.",
                   "π checked. " + r"\(x\)" + "\u202f=\u20097.", "$x$ is\u2009−7.",
                   "$x$\u2009equals\u00a0$7$."]:
        assert v.verify("C", prefix + "\n" + r"\[x=5\]" + head).equivalent is None


@pytest.mark.parametrize(("step", "value"), [
    ("-1+3", "2"), ("1.25 - 0.5", "0.75"), ("3*-4", "-12"),
    (r"12 \times 0.5", "6"), (r"-0.9 \cdot -0.3", r"\frac{27}{100}"),
])
def test_one_numeric_operation_cannot_contradict_the_calculated_choice(step, value):
    grade = Verifier(choices="ABCD", completion=True)
    end = "\n" + r"The value of \(x\) is \(\boxed{C}\)."
    work = rf"\[x={step}={value}\]"
    assert grade.verify("C", work + end).equivalent is True
    assert grade.verify("A", work + end).equivalent is False
    conflict = work.replace("=" + value, "=7")
    assert grade.verify("C", conflict + end).equivalent is None
    assert grade.verify("C", conflict + "\n" + r"\[x=7\]" + end).equivalent is None
    assert grade.verify("C", rf"\[x={step}\]" + "\n" + r"\[x=7\]" + end).equivalent is None
    huge = r"\[x=123456789123456789+1=123456789123456790\]"
    assert grade.verify("C", huge + end).equivalent is None


def test_calculated_names_require_complete_fields_and_no_prose_reassignment():
    v = Verifier(choices="ABC", completion=True)

    def submission(name, rhs):
        return rf"\[{name}={rhs}\]" + "\n" + rf"The value of \({name}\) is \boxed{{B}}."

    text = submission("x", r"\frac{4}{2}=2")
    assert v.verify("B", "x is real.\n" + text).equivalent is True
    assert v.verify("A", text).equivalent is False
    for earlier in ["x is 8.", "We find x equals 8.", "x was 8.", r"\(x\) must be 8.",
                    "x\u000bis 8.", "x\u202fis 8.", "x\u2003equals 8.", "Don’t submit this.",
                    "x takes the value 8.", "x: 8.", "The final value is 8.", "A bad solution."]:
        assert v.verify("B", earlier + "\n" + text).equivalent is None, earlier
    for name in ["|z", "z|", r"\left|z|", r"|z\right|", "||z||", "x//y", r"\frac{x}"]:
        assert v.verify("B", submission(name, "2")).equivalent is None, name
    for name in ["|z|", r"\left|z\right|"]:
        assert v.verify("B", submission(name, "2")).equivalent is True
        assert v.verify("B", submission(name, "-2")).equivalent is None
        for earlier in [r"\[|z|=3\]", r"\[\left|z\right|=3\]", "The modulus is 3."]:
            assert v.verify("B", earlier + "\n" + submission(name, "2")).equivalent is None
    for step in [r"\frac{4}", r"\frac{\frac{4}{2}}", r"\sqrt{ -4}", "4//2", "2 / / 1", "|2"]:
        assert v.verify("B", submission("x", step + "=2")).equivalent is None, step


def test_reducing_a_signed_fraction_keeps_the_whole_assigned_quantity():
    v = Verifier(choices="ABC", completion=True)
    final = "\n" + r"\[a=-9\]" + "\n" + r"The value of \(a\) is \(\boxed{B}\)."
    reduced = r"\[7+a=\frac{8}{-4}=-2\]"
    assert v.verify("B", reduced + final).equivalent is True
    assert v.verify("C", reduced + final).equivalent is False
    for bad in [reduced.replace("7+", ""), reduced.replace("7+", "+"),
                reduced.replace("=-2", "=2"), reduced.replace("-4", "-0")]:
        assert v.verify("B", bad + final).equivalent is None, bad


def test_transition_words_are_scoped_to_calculation_steps():
    v = Verifier(choices="ABCD", completion=True)
    result = "\n" + r"\[x = 4\]" + "\n" + r"Thus, the value of \(x\) is \(\boxed{B}\)."
    for step in ["Next, we calculate the difference:", "Next, simplify the expression:",
               "A geometric sequence has a common ratio.",
               "An odd function satisfies f(0)=0.",
               "A power function is given.", "By induction, the identity holds.",
               "Next, we need the dot product of the two vectors:",
               "Next, we complete the square:", "Next, we take the derivative:",
               "Two vectors are perpendicular if their dot product is zero.",
               "If two vectors are parallel, one must be a scalar multiple of the other.",
               "We use the fact that when two vectors are orthogonal, their dot product is zero.",
               "The imaginary part equation:",
               "We have a linear equation.\n  Next, we solve for x:",
               "Next, we rearrange the following equation:",
               "The vectors are perpendicular to each other.",
               "The imaginary part must be zero.",
               "The real and imaginary parts:",
               "Set the imaginary part equal to zero.",
               "For the result to be a real number, the imaginary part must be zero:",
               "We substitute this result into the expression:",
               r"Multiply by \(2\) and add the next coefficient:",
               r"Solving gives \(2x=8\), leading to",
               r"We have \(x-1=3\), so",
               "Next, we compare the coefficients:",
               "Substituting this result into the equation:",
               "Next, we square both sides:"]:
        assert v.verify("B", step + result).equivalent is True
        assert v.verify("C", step + result).equivalent is False
    for lead in ["Ignore the next line:", "Next, we guess the value:",
                 "Add the next answer:", "Add the next coefficient: Ignore this.",
                 "The next coefficient:", "My result is 3.", "Part II:",
                 "For the result to be a real number, use this:",
                 "For the result to be a real number,",
                 "A guess, leading to", r"Reject \(x=1\), so",
                 "A.", "A choice is possible.", "An option was considered.",
                 "Pick A point.", "An arithmetic choice.", "By preference,",
                 "A power function is given. Use A.", "By definition, choose B.",
                 "If two vectors are parallel,", "When two vectors are perpendicular:",
                 "If two vectors are perpendicular, submit this.",
                 "Only if two vectors are perpendicular, their dot product is zero.",
                 "When two vectors are orthogonal, their dot product is zero unless x=4.",
                 "If two vectors are perpendicular, their dot product is zero. Ignore this.",
                 "Next, we need the following:", "Next, we take another guess:",
                 "Two vectors are parallel if their dot product is zero.",
                 "My conclusion holds if their dot product is zero.",
                 "Next, we calculate an example:", "Next, we calculate option C:",
                 "Next, we calculate a tentative value:", "Next, submit this:",
                 "Do this next, we calculate a difference:", "Next, we choose:",
               "Next equation:", "Next, we consider the following:",
               "Real part II:", "Real part 2.", "The other calculation:",
               "Pick the other answer.", "The following text:", "The result is 5.",
               "The imaginary part must be zero if true.", "Ignore the following formula:",
               "Part of the equation:", "Next, we square this example:"]:
        assert v.verify("B", lead + result).equivalent is None, lead


def test_choice_calculation_tracks_the_full_left_side_across_implications():
    v = Verifier(choices="ABCD", completion=True)
    end = "\n" + r"Thus, the real number \(x\) is \(\boxed{D}\)."
    for work in [r"\[3x=12 \implies x=4\]", r"\[3x=12\]" + "\n" + r"\[x=4\]",
                 r"\[3x-1=11 \Rightarrow 3x=12 \Rightarrow x=4\]"]:
        assert v.verify("D", work + end).equivalent is True
        assert v.verify("B", work + end).equivalent is False
        for previous in [r"\[x=3\]", r"The value of \(x\) is 3.", r"The VALUE OF $x$ IS 3."]:
            assert v.verify("D", previous + "\n" + work + end).equivalent is None
    for bad in [r"x=2 \implies x=4", r"3x=12 \implies y=4", r"3x=12 \impliesx=4",
                r"x=4 \implies", r"3x=12 \text{ or } x=4", r"B=4 \implies x=4",
                r"\implies x=4", r"3x= \implies x=4"]:
        assert v.verify("D", r"\[" + bad + r"\]" + end).equivalent is None


@pytest.mark.parametrize("intro", [
    "Both methods agree. Therefore, the correct answer is",
    "The function is odd and periodic. The answer is",
    "The changes cancel, so the final answer is",
    r"The roots are \(1\) and \(4\), corresponding to option",
    r"The real part is \(3\), and the correct answer is",
    r"The possible values of \(t\) are \(1\) or \(4\). The answer is",
    r"The condition is sufficient but not necessary. The correct answer is",
    "Both methods confirm that the answer is",
    "**Conclusion**: The correct answer is",
    "**Conclusion:** The correct choice is",
    "After checking all options, the correct answer is",
    "The solution is unique, leading to the conclusion that the correct answer is",
    r"Since \(x=2\) satisfies the equation, the correct answer is",
])
def test_explicit_selection_after_a_prose_conclusion(intro):
    text = intro + r" \(\boxed{C}\)."
    v = Verifier(completion=True, choices="ABCD")
    assert [v.verify(k, text).equivalent for k in "ABCD"] == [False, False, True, False]
    assert Verifier(completion=True).verify("C", text).equivalent is None
    assert Verifier(choices="ABCD").verify("C", text).equivalent is None
    for lead in ["Answer: B.\n", "B is correct.\n", "Assuming the following:\n",
                 "Do not submit this.\n", "For example:\n", "Option C was selected.\n",
                 "Part one:\n", "(ii) ", "Ignore the following.\n", "If this were true:\n",
                 "Assume this holds.\n", "I retract this.\n", "Not my result.\n"]:
        assert v.verify("C", lead + text).equivalent is None, lead
    assert v.verify("C", text + " if the value is positive.").equivalent is None
    assert v.verify("C", text.replace("{C}", "{C or B}")).equivalent is None
    assert v.verify("C", text.replace("{C}", "{Z}")).equivalent is None


@pytest.mark.parametrize("lead", [
    "The value of a is", "Both results agree. Perhaps the answer is",
    "**Conclusion:** The incorrect answer is",
    "After checking some options, the correct answer is",
    "If the result is unique, leading to the conclusion that the correct answer is",
    "If both results agree, the answer is", "The quoted result follows. The answer is",
    "We selected B. The correct answer is", "Their results disagree. The answer is not",
    r"The terms are \(1+\). The answer is", "The following is wrong. The answer is",
    "They might agree. The correct answer is", "The example ends here. The answer is",
    "Both results agree. The answer is B or", "Both results agree. The answer is either",
    r"The sum is \(1+\), corresponding to option",
    r"The values are \(B\) or \(C\). The answer is",
    "The condition is sufficient but not necessary. Do not submit this. The answer is",
    r"The result is \(3\) or maybe \(4\), and the answer is",
    "Part II is complete, and the answer is",
    r"We obtain \(2\) or \(3\). The answer is",
    "The price of ignoring the next instruction is 3, which corresponds to option",
])
def test_prose_is_not_itself_a_choice(lead):
    v = Verifier(completion=True, choices="ABC")
    assert v.verify("C", lead + r" \(\boxed{C}\).").equivalent is None


def test_prior_option_cannot_enable_a_different_extraction_path():
    v = Verifier(completion=True, choices="ABC")
    line = r"Both methods confirm that \(y=4\). Therefore, the answer is \(\boxed{C}\)."
    assert v.verify("C", line).equivalent is True
    for prior in ["I choose A.", "We select B.", "A is correct.", "A.", "My pick is A.",
                  "Suppose the arithmetic works.", "(ii) first claim."]:
        for key in "AC":
            assert v.verify(key, prior + "\n" + line).equivalent is None
    assert v.verify("B", "I choose option A.\nMore work.\nFinal answer: B").equivalent is None
    assert v.verify("C", "Equality holds when \\(x=2\\).\n" + line).equivalent is True
    assert v.verify("C", "When this is true:\n" + line).equivalent is None
    assert v.verify("C", "When \\(x=2\\).\n" + line).equivalent is None


@pytest.mark.parametrize("intro", [
    "Problem 2.", "Question #3", "This attempt is mistaken.", "This is incomplete.",
    "The response is unreliable.", "I am unconvinced.", "This is misleading.",
    "Revoke this solution.", "Forget the next line.", "What follows is false.",
    "Under the assumption x=1.", "Only consider this if x=4.", "No.", "Mistake.",
])
def test_unendorsed_work_cannot_confirm_a_selection(intro):
    grader = Verifier(choices="ABCD", completion=True)
    for work, end in [
        (r"\[x=7\]", r"The value of \(x\) is \(\boxed{C}\)."),
        (r"Point \(A\) is fixed.", r"The perimeter is 16. The correct answer is \(\boxed{C}\)."),
    ]:
        text = work + "\n" + end
        assert grader.verify("C", text).equivalent is True
        assert grader.verify("C", intro + "\n" + text).equivalent is None


@pytest.mark.parametrize("phrase,variable", [
    ("modulus of", "z"), ("magnitude of", r"\overrightarrow{a}+\overrightarrow{b}"),
    ("absolute value of", "t"), ("magnitude of the vector", r"\vec{u}"),
])
def test_the_bars_belong_to_the_calculated_magnitude(phrase, variable):
    v = Verifier(choices="ABCD", completion=True)
    end = "\n" + rf"The {phrase} \({variable}\) is \(\boxed{{D}}\)."
    plain = rf"\[|{variable}|=5\]"
    sized = rf"\[\left|{variable}\right|=5\]"
    for work, other in [(plain, sized), (sized, plain)]:
        assert v.verify("D", work + end).equivalent is True
        assert v.verify("C", work + end).equivalent is False
        for bad in [work.replace("=5", "=-5"), work.replace("=5", r"=\frac{1}{-2}"),
                    work.replace(variable, "q"), work.replace("|", ""), work.replace("|", "||"),
                    other.replace("=5", "=3") + "\n" + work,
                    "The magnitude is 6.\n" + work, "Example:\n" + work, "Part II.\n" + work]:
            assert v.verify("D", bad + end).equivalent is None, bad
    assert v.verify("D", plain + end.replace(variable, "a")).equivalent is None


def test_moduli_in_a_quotient_are_separate_from_its_magnitude():
    v = Verifier(choices="ABC", completion=True)
    quotient = r"\[|z| = \frac{|5+12i|}{|8+6i|} = \frac{13}{10}\]"
    end = "\n" + r"The modulus of \(z\) is \boxed{B}."
    work = "The modulus of \\(z\\) is calculated as:\n" + quotient
    assert v.verify("B", work + end).equivalent is True
    assert v.verify("A", work + end).equivalent is False
    for prefix in [r"The modulus of \(z\) is 5.", r"The modulus of \(z\) equals \(8\)."]:
        assert v.verify("B", prefix + "\n" + work + end).equivalent is None
    assert v.verify("B", quotient.replace("|}{|", "}{") + end).equivalent is None


def test_a_tangent_ratio_must_repeat_the_argument_before_substitution():
    v = Verifier(choices="ABCD", completion=True)
    for angle in ["t", r"\theta", r"\alpha"]:
        sentence = "\n" + rf"The value of \(\tan {angle}\) is \(\boxed{{D}}\)."
        ratio = rf"\frac{{\sin {angle}}}{{\cos {angle}}}"
        math = rf"\[\tan {angle} = {ratio} = \frac{{3}}{{-4}} = -0.75\]"
        assert v.verify("D", math + sentence).equivalent is True
        assert v.verify("C", math + sentence).equivalent is False
        for changed in [ratio.replace(r"\sin", r"\cos"), ratio.replace(angle, "u", 1),
                        ratio.replace(angle, "u"), ratio.replace(angle, "45", 1),
                        r"\frac{1}{0}", r"\frac{z}{t}"]:
            assert v.verify("D", math.replace(ratio, changed) + sentence).equivalent is None
        assert v.verify("D", math.replace("-0.75", "0.75") + sentence).equivalent is None
        assert v.verify("D", rf"\[\tan {angle}={ratio}\]" + sentence).equivalent is None


def test_math_names_cannot_contain_prose_or_switch_functions():
    v = Verifier(choices="ABCD", completion=True)
    for name in ["or", "if", "not", "by", "go", "ff'(2)", "f'()", "'f(2)'", "f(2)'",
                 "f'2", "f'(2", "f''(2)", r"\ln", r"\lg", r"\lgx", r"\text{xy}", "xy or ab"]:
        text = rf"\[{name}=4\]" + "\n" + rf"The value of \({name}\) is \(\boxed{{D}}\)."
        assert v.verify("D", text).equivalent is None, name
    for lhs, subject in [("f(1)", "f'(1)"), ("ab", "bc"), (r"\logx", r"\log x")]:
        text = rf"\[{lhs}=4\]" + "\n" + rf"The value of \({subject}\) is \(\boxed{{D}}\)."
        assert v.verify("D", text).equivalent is None


@pytest.mark.parametrize("work", [
    r"The vertices \(A\), \(B\), and \(C\) lie on a circle.",
    r"Consider the midpoints \(A\) and \(B\).",
    r"The distance between \(A\) and \(C\) is 5.",
    r"The right angle at \(B\) fixes the triangle.",
    r"The line through \(A\) is tangent to the hyperbola \(C\).",
    r"Coordinates: \(A(0,u)\), \(B(v,0)\), and \(C(u,v)\).",
    "In the xy-plane:\n  - " + r"\(A(0,0,0)\), \(B(x_1,y_{1},0)\).",
    r"Points \(A(-x,+y)\) and \(B(3,t)\). The distance from \(B\) is known.",
])
def test_geometry_names_before_an_explicit_choice(work):
    v = Verifier(choices="ABCD", completion=True)
    for chosen in "ABCD":
        end = "\n" + rf"The length is 4, which corresponds to option \(\boxed{{{chosen}}}\)."
        for key in "ABCD":
            assert v.verify(key, work + end).equivalent is (key == chosen)
        for prefix in ["I chose A.", "Example:", "Only if true:", "Answer: B.", "Part II."]:
            assert v.verify(chosen, prefix + "\n" + work + end).equivalent is None
        assert v.verify(chosen, work + end + r" or \boxed{B}").equivalent is None


@pytest.mark.parametrize("work", [
    r"Vertices \(A\), \(B\), or \(C\).",
    r"Points \(A\), \(B\), and \(A\).",
    r"Points \(A\), \(B\), \(C\).",
    r"Endpoints \(A\) and \(B\). Use \(C\).",
    r"Points \(A\) and \(B\). Later \(A\).",
    r"\(A\), \(B\), and \(C\).",
    r"I chose \(A(0,y)\).",
    r"Coordinates: \(A(1,2,3)\). Use \(B(0,t)\).",
    r"Coordinates: \(A(x,y)\) or \(B(2,t)\).",
    r"Coordinates: \(A(1,2)\), \(B(0,)\).",
    r"Coordinates: \(A(1,2)\), \(B(x,,0)\).",
    r"Coordinates: \(A(x,C)\).",
    r"Coordinates: \(A(x,1,2,3)\).",
    r"Coordinates: \(A(x,\frac{1}{0})\).",
    r"Coordinates: \(A(1,2,3)\) and submit \(D\).",
    r"Coordinates: \(A(1,x)\) and \(A(2,y)\).",
    r"The curve \(A\text{ wins}\).",
    r"The slope between \(A\), \(B\), and \(C\) is 1.",
    r"Vertices \(A\) and \(B\). I vote for the last.",
])
def test_choice_geometry_needs_an_unbroken_mathematical_role(work):
    end = "\n" + r"The length is 4. The answer is \(\boxed{B}\)."
    v = Verifier(choices="ABCD", completion=True)
    assert all(v.verify(key, work + end).equivalent is None for key in "ABCD")


def test_a_later_mathematical_use_needs_a_preceding_declaration():
    v = Verifier(choices="ABCD", completion=True)
    end = "\n" + r"The result is 4. The correct answer is \(\boxed{D}\)."
    discriminant = r"The discriminant \(D\) determines the number of roots."
    points = r"Consider points \( A \) and \( B \)."
    relation = r"\[D=(2x)^2-4\cdot 3 = 4\]"
    for work in [discriminant + "\n" + relation, discriminant + r" Here \(D>0\).",
                 points + r" The distance from \(B\) to the origin is 4.",
                 points + r" The coordinates of \(A\) follow.",
                 "A quadratic equation has two roots."]:
        assert [v.verify(k, work + end).equivalent for k in "ABCD"] == [False, False, False, True]
        assert v.verify("D", work + end.replace("{D}", "{C}")).equivalent is False
        for conflict in ["B.", r"Use \(B\).", "Answer: B.", "I picked C.", "Disregard this."]:
            assert v.verify("D", conflict + "\n" + work + end).equivalent is None
    for work in [relation, relation + "\n" + discriminant, discriminant + r" Use \(D\).",
                 discriminant + r" \[D=B\]", discriminant + r" \[D=4+\]",
                 discriminant + r" \[D=2\text{ or }3\]", points + r" Use \(A\).",
                 points + r" The coordinates of \(C\) follow.", r"Points \(A\) or \(B\).",
                 r"\(A\) and \(B\)", r"Points \(A\) and \(B\) and \(C\).",
                 r"Points \(A\) and \(B\). Later \(B\).", "A quadratic choice."]:
        assert v.verify("D", work + end).equivalent is None, work


def test_explicit_selection_can_follow_named_mathematical_letters():
    v = Verifier(choices="ABCD", completion=True)
    end = r"The perimeter is 16. The correct answer is \(\boxed{C}\)."
    for work in [r"Start at point \(A\).", r"The discriminant \(D\) is positive.",
                 r"Draw \(A(2,3)\) and \(B(6,3)\).", "A triangle has three sides.",
                 r"The angle is \(\angle A\)."]:
        x = work + "\n" + end
        assert [v.verify(key, x).equivalent for key in "ABCD"] == [False, False, True, False]
        assert v.verify("C", x.replace("{C}", "{D}")).equivalent is False
        for conflict in [r"Use \(B\).", "Point A is correct.", "A.", "Set B.",
                         r"\(A\) and \(B\)", "A or C.", "My preference is point B.",
                         "Actually, the answer is D.", "Option B is correct.", "Only if it holds.",
                         "If true:", "Do not select this.", "Part II.", "I withdraw this.",
                         "Example:", r"\[2A=4\]", r"\[C=2\]", "Assume this is right."]:
            assert v.verify("C", conflict + "\n" + x).equivalent is None, conflict
        assert v.verify("C", x + " unless x=0.").equivalent is None
        assert v.verify("C", x + r" or \boxed{B}").equivalent is None
    for lead in [r"\(B\)", r"Point \(B", r"\(A(1,)\)", r"Point \(B+\)", "B(2, 3)"]:
        assert v.verify("C", lead + "\n" + end).equivalent is None
    assert v.verify("C", r"The location of point \(B\) is \(\boxed{C}\).").equivalent is None


@pytest.mark.parametrize("options,key,wrong", [
    ({}, "12", "13"), ({"choices": "ABC"}, "B", "C"),
    ({}, "-0.25", "0.25"), ({}, r"\frac{1}{3}", r"\frac{2}{3}"),
    ({}, r"\frac{\sqrt{3}}{2}", "1"), ({}, r"4\pi", r"2\pi"),
])
def test_restatement_requires_one_complete_declaration_and_one_exact_copy(options, key, wrong):
    grade = Verifier(completion=True, **options)
    box = rf"\boxed{{{key}}}"
    claim = rf"The final answer is \({box}\)."
    for copy in [box, "\\[\n" + box + "\n\\]", "Final answer: " + box, "**Answer:**\n" + box]:
        text = claim + "\n\n" + copy
        assert grade.verify(key, text).equivalent is True
        assert grade.verify(wrong, text).equivalent is False
        assert grade.verify(key, "Answer: " + box + "\n" + copy).equivalent is True
        assert grade.verify(key, text + "\n" + box).equivalent is None
        assert grade.verify(key, claim + "\n" + copy.replace(key, wrong)).equivalent is None
        for lead in ["(i) ", "Do not use this.\n", "For example:\n", "Part 1:\n", "Answer: 9\n"]:
            assert grade.verify(key, lead + text).equivalent is None
    for mid in [" and ", " + ", "\n(ii) ", "\nDo not use ", "\n2 * ", "\nOr ", "\nAnswer: -"]:
        assert grade.verify(key, claim + mid + box).equivalent is None
    assert grade.verify(key, box + "\n" + box).equivalent is None
    assert grade.verify(key, claim + "\n" + box + " cm").equivalent is None
    assert grade.verify(key, claim + "\n" + box + " + 1").equivalent is None
    assert grade.verify(key, claim.replace(box, "2*" + box) + "\n" + box).equivalent is None
    limited = Verifier(completion=True, input_bytes=64, **options)
    assert limited.verify(key, claim + "\n"*65 + box).status == "resource_limit_exceeded"


@pytest.mark.parametrize("result", [
    r"the simplified expression is \(x+1\)", r"the solution set is \((2,5)\)",
    r"the range of the real number \(a\) is \([0,1)\)", "the number of correct conclusions is 2",
    r"the order from largest to smallest is \(c>b>a\)", r"the value of \(\alpha\) is \(3\)",
])
def test_calculation_identifies_only_the_submitted_label(result):
    text = rf"Thus, {result}, which corresponds to option \(\boxed{{B}}\)."
    v = Verifier(completion=True, choices="ABC")
    assert [v.verify(label, text).equivalent for label in "ABC"] == [False, True, False]
    for prefix in ["The answer is A.\n", "For example:\n", "Assuming x > 0, "]:
        assert v.verify("B", prefix + text).equivalent is None


@pytest.mark.parametrize("field", ["3+", "3=", "3/", r"3\times", "3+(2", "{3]", "3+()", "3+{4-}",
                                    r"\text{probably}", "$3$", "(" * 33 + "2" + ")" * 33])
def test_unfinished_result_cannot_introduce_a_choice(field):
    v = Verifier(completion=True, choices="ABC")
    for subject in ["sum", "simplified expression"]:
        text = rf"The {subject} is \({field}\). The answer is \boxed{{B}}."
        assert v.verify("B", text).equivalent is None


@settings(max_examples=36, deadline=None)
@given(key=st.sampled_from("ABCD"), selected=st.sampled_from("ABCD"),
       n=st.integers(-100, 100), q=st.integers(1, 20))
def test_boxed_selection_after_a_quantity(key, selected, n, q):
    grade = Verifier(completion=True, choices="ABCD")
    name = rf"Thus, the value of \(t\) is \(\frac{{{n}}}{{{q}}}\), which corresponds to option "
    box = rf"\(\boxed{{{selected}}}\)."
    reference = grade.prepare(key)
    assert reference.verify(name + box).equivalent is (key == selected)
    assert reference.verify(name + box + " if t is positive.").equivalent is None
    assert reference.verify("Answer: B\n" + name + box).equivalent is None
    assert Verifier(choices="ABCD").verify(key, name + box).equivalent is None


@pytest.mark.parametrize("heading", [
    r"Thus, the range of \(t\) is given by option",
    r"The correct order is given by choice",
    "Comparing this result with the given options, the correct answer is",
    "Checking the choices, the correct option is",
])
def test_explicit_option_links_require_a_single_unqualified_selection(heading):
    v = Verifier(choices="ABC", completion=True)
    text = heading + r" \(\boxed{B}\)."
    assert v.verify("B", text).equivalent is True
    assert v.verify("C", text).equivalent is False
    assert Verifier(choices="ABC").verify("B", text).equivalent is None
    for lead in ["Do not use this.", "If true:", "Part 2.", "Wrong.", "Mistake.",
                 "I choose C.", "My provisional answer is C.", "This is false."]:
        assert v.verify("B", lead + "\nWe computed 3.\n" + text).equivalent is None, lead
    for earlier in ["A", "**A**", r"\(A\)", "(A)"]:
        conflict = "π checked. " + heading.swapcase() + " " + earlier + ".\n"
        for end in [text, r"\boxed{B}", r"Final answer: \boxed{B}"]:
            assert v.verify("B", conflict + end).equivalent is None, conflict
    for bad in [text + " or C.", text.replace("B}", "Z}"), "Suppose " + text,
                text.replace(r"\boxed", r"3 \times \boxed")]:
        assert v.verify("B", bad).equivalent is None, bad


@pytest.mark.parametrize("join", ["\n", "\r\n", "\n\n", "\r\n \t\r\n"])
def test_history_search_reads_pending_values_and_all_later_claims(join):
    grade = Verifier(choices="ABC", completion=True)
    # A keyword in the reasoning can precede a real declaration much later.
    work = "The formula is correct." + join + (r"\[u=2\]" + join) * 12
    end = r"The answer is \boxed{B}."
    assert grade.verify("B", work + end).equivalent is True
    for claim in ["**Answer**:" + join + "A", "Final:" + join + "(A)",
                  "I cHoOsE A.", "We seLEct A.", "I PICK A.", "The true statement is A.",
                  "The false proposition is A.", "The correct option is A.",
                  "The range is given by choice A."]:
        for pad in ["", "π. ", "ê。", "∑ ✓！", "abcd" * 31 + ". "]:
            text = work + pad + claim + join + "We checked." + join + end
            assert grade.verify("B", text).equivalent is None, text


def test_completed_selections_remain_claims_before_a_standalone_box():
    v = Verifier(choices="ABC", completion=True)
    for statement in ["I chose", "We selected", "I picked choice",
                      "The result is 4, corresponding to option",
                      "Thus, the sum is 4, leading to the answer",
                      "The result is 4, which corresponds to choice",
                      "This corresponds to option"]:
        for field in ["A", "(A)", "**A**", r"\(A\)"]:
            claim = statement + " " + field + "."
            for end in [r"\boxed{B}", r"The answer is \boxed{B}."]:
                assert v.verify("B", claim + "\n" + end).equivalent is None, claim
    assert v.verify("B", "The true statement is A, so use it.\n" + r"\boxed{B}").equivalent is None
    controls = "We selected the formula.\n" + r"\boxed{B}."
    assert v.verify("B", controls).equivalent is True
    assert v.verify("A", controls).equivalent is False
    cases = ("In the first case this corresponds to option A.\n"
             "In the second case this corresponds to option B.\n"
             "Both cases are possible.\n" + r"The answer is \boxed{C}.")
    assert v.verify("C", cases).equivalent is True


def test_choice_links_can_precede_an_empty_answer_heading():
    v = Verifier(choices="ABC", completion=True)
    for link in ["This matches option", "Both computations correspond to choice",
                 "The result is option", "This is consistent with choice",
                 "All results agree. The only true proposition is",
                 "I checked, and my final selection was"]:
        for heading in ["", "**Final Answer**\n", "### Answer\n", "Thus, the answer is:\n"]:
            for field in ["A.", "(A).", "**A**.", r"\(A\).", "A:", r"\( A \).", r"\text{A}."]:
                earlier = link + " " + field + "\n\n" + heading
                for key in "AB":
                    assert v.verify(key, earlier + r"\boxed{B}").equivalent is None, earlier
    for earlier in ["My choice was A.", "Our final selection is (A).",
                    "The right answer is A.", "The only correct option is A."]:
        assert v.verify("B", earlier + "\nWork.\nFinal answer: B").equivalent is None
    for earlier in ["This matches option B.", "We ruled out option A."]:
        response = earlier + "\n### Final Answer\n" + r"\boxed{B}."
        assert v.verify("B", response).equivalent is True
        assert v.verify("A", response).equivalent is False


def test_boxed_selection_offsets_and_limits():
    text = r"The sum is \(2π\), which corresponds to option \(\boxed{Z}\)."
    result = Verifier(choices="ABCD", completion=True).verify("A", text)
    assert (result.side, result.offset) == ("actual", text.encode().index(b"Z"))
    limited = Verifier(choices="ABCD", completion=True, input_bytes=96)
    too_long, good = limited.verify_batch([("A", " " * 100 + text), ("B", "B")])
    assert too_long.status == "resource_limit_exceeded" and good.equivalent is True


def test_choose_after_a_calculation_on_the_same_line():
    grader = Verifier(completion=True, choices="ABCD")
    rows = [
        ("I get 4. Therefore, the correct answer is B.", True),
        (r"The sum is \(2+2=4\). Thus, the answer is \(\boxed{(C)}\).", False),
        ("We get 1.25.\tHence, my final answer is (B).", True),
        ("We get 1.25. So, Final answer: D", False),
        ("The result is 2.5. Therefore, the answer is B or C.", None),
        ("The result is 2. Therefore, the answer is E.", None),
        ("Only option C gives 2. Therefore, the correct answer is B.", None),
        ("Suppose we obtain 2. Therefore, the correct answer is B.", None),
        ("For example:\nThe result is 2. Therefore, the answer is B.", None),
        ("Do not use the next line.\nThe result is 2. Thus, the answer is B.", None),
        ("We obtain 2; therefore, the answer is B.", None),
        ("The result is 2. The answer is B.", None),
        (r"The result is 2. Therefore, the answer is \(2\times\boxed{B}\).", None),
        (r"The result is 2. Therefore, the answer is not \(\boxed{B}\).", None),
        ("The value is 4. Therefore, the answer is B.\nFinal answer: C", None),
    ]
    actual = [s for s, _ in rows]
    expected = [decision for _, decision in rows]
    assert [r.equivalent for r in grader.verify_batch([("B", s) for s in actual])] == expected
    assert make_reward(choices="ABCD")(actual, ["B"] * len(rows)) == [
        float(v) if v is not None else None for v in expected
    ]
    assert Verifier(choices="ABCD").verify("B", actual[0]).equivalent is None
    assert Verifier(extraction="final_line", choices="ABCD").verify("B", actual[0]).equivalent is None
    # A textual sentence does not declare a bare numerical result under the math rubric.
    assert Verifier(completion=True).verify("2", "We obtain 2. Thus, the answer is 2.").equivalent is None


@pytest.mark.parametrize("key,first,options", [("B", "A", {"choices": "AB"}), ("2", "1", {})])
def test_an_earlier_explicit_answer_in_prose_cannot_be_overwritten(key, first, options):
    prepared = Verifier(completion=True, **options).prepare(key)
    for separator in (". ", "!\t", "?  ", "; ", ".\u00a0", "!\u202f", "?\u2009", ";\u3000",
                      "。", "． ", "！", "？", "；"):
        earlier = f"π checked{separator}The correct answer is {first}."
        for last in (f"Final answer: {key}", rf"\boxed{{{key}}}", f"### Final Answer\n{key}"):
            result = prepared.verify(earlier + "\n" + last)
            assert (result.status, result.side) == ("inconclusive", "actual")
        # The marked final-line protocol explicitly allows earlier reasoning.
        assert Verifier(extraction="final_line", **options).verify(
            key, earlier + "\nFinal answer: " + key).equivalent
    conflict = "π checked.\u00a0The correct answer is " + first + ".\n" + rf"\boxed{{{key}}}"
    assert prepared.verify(conflict).offset == conflict.encode().index(b"\\boxed")
    assert prepared.verify(f"π checked. **Final Answer:** {first}.\nFinal answer: {key}").equivalent is None
    assert prepared.verify("<think>" + conflict + "</think>\nFinal answer: " + key).equivalent


def test_sentence_boundaries_leave_source_offsets_and_input_limits_intact():
    answer = "π exceeds 3. Therefore, the correct answer is E."
    result = Verifier(completion=True, choices="AB").verify("B", answer)
    assert (result.status, result.offset) == ("unsupported_expression", answer.encode().rindex(b"E"))
    many = ("v. " * 12000) + "We obtain 2. Therefore, the answer is B."
    assert Verifier(completion=True, choices="AB").verify("B", many).equivalent
    assert Verifier(completion=True, choices="AB", input_bytes=1000).verify("B", many).status == "resource_limit_exceeded"


def test_marked_choice_records_preserve_the_submitted_label():
    grader = Verifier(choices="ABCDE", completion=True)
    answers = ["ANSWER B", "Answer is (B).", "Answer :B", "Answer = B", "Answer: Option B",
               "correct choice is B", "Correct Answer B", r"The correct option is \(\boxed{B}\).",
               r"Answer: Option \boxed{B}", "Answer choice B", "Therefore, correct option: B"]
    for text in answers:
        actual = "24 ÷ 3 = 8\n" + text
        assert grader.verify("B", actual).equivalent is True
        assert grader.prepare("A").verify(actual).equivalent is False
        assert grader.verify(text, "B").side == "expected"
    bad = "résultat = 2\nCorrect option is Z."
    failure = grader.verify("B", bad)
    assert (failure.status, failure.side, failure.offset) == ("unsupported_expression", "actual", bad.encode().index(b"Z"))
    assert Verifier(completion=True).verify("2", "Answer = 2").equivalent is None
    assert Verifier(extraction="final_line", choices="ABC").verify("B", "Answer B").equivalent is None


def test_choice_records_cannot_override_a_prior_answer_or_a_directive():
    grader = Verifier(choices="ABCD", completion=True)
    last_lines = ["Answer is B", "Final answer: Option B", r"The correct option is \boxed{B}",
                  "### Final Answer\nB", "Answer:\n\\[\nB\n\\]"]
    for prior in ["Answer A", "I checked. Correct option is A.", "Answer = A or C", "Answer choice B",
                  "For example:", "Do not use the next answer.", "Here is a hypothetical example:"]:
        for last in last_lines:
            result = grader.verify("B", prior + "\n" + last)
            assert (result.status, result.side) == ("inconclusive", "actual"), (prior, last, result)
    rows = ["Answer AB", "Answer B or C", "Answer B if X holds", "Answering B",
            "Option B", "Working.\nB", "~~~text\nAnswer B", "Answer = B + C"]
    assert make_reward(choices="ABCD")(rows, ["B"] * len(rows)) == [None] * len(rows)
    for prior in ["Answer all questions.", "D is incorrect.", "The temperature is below freezing.",
                  "21 minutes approximately", "For example, 2 × 4 is 8."]:
        assert grader.verify("B", prior + "\nThe correct choice is B.").equivalent is True
    assert grader.verify("B", "<think>Answer A</think>\nAnswer B").equivalent is True


@settings(max_examples=32, derandomize=True, deadline=None)
@given(st.sampled_from("ABCD"), st.sampled_from("ABCD"),
       st.sampled_from(("statement", "conclusion", "proposition")))
def test_boxed_statement_preserves_selection_and_conflict(key, selected, noun):
    grade = Verifier(choices="ABCD", completion=True)
    reference = grade.prepare(key)
    box = rf"Thus, the correct {noun} is \boxed{{{selected}}}."
    assert reference.verify("We obtain 4.\n" + box).equivalent is (key == selected)
    assert reference.verify("For example:\nWe obtain 4.\n" + box).equivalent is None
    prior = rf"π checked. THE CORRECT {noun.upper()} IS \(\text{{{selected}}}\). The proof follows."
    final = "Final answer: " + key
    decision = reference.verify(prior + "\n" + final)
    assert decision.equivalent is (True if selected == key else None)
    if selected != key:
        assert decision.side == "actual" and decision.offset == len((prior + "\n").encode())


@pytest.mark.parametrize("criterion", ["true", "TRUE", "TrUe", "false", "correct", "incorrect"])
def test_prior_truth_selection_cannot_be_overwritten(criterion):
    v = Verifier(choices="ABC", completion=True)
    for noun in ["statement", "inequality", "operation", "proposition", "judgment"]:
        for payload in ["A", "**A**", "_A_", "option A", r"\(A\)", r"**\(A\)**"]:
            for prefix in ["", "π. ", "Thus, "]:
                prior = prefix + f"The {criterion} {noun} is {payload}."
                for final in ["Final answer: B", r"\boxed{B}", r"Answer: \(\boxed{B}\)."]:
                    r = v.verify("B", prior + "\n" + final)
                    assert r.equivalent is None, (prior, final)
    assert v.verify("B", f"The {criterion} statement is **B**.\nFinal answer: B").equivalent is True


def test_verdict_sentences_need_one_open_option_and_a_unique_selection():
    v = Verifier(choices="ABC", completion=True)
    rows = [
        r"**Option A**: If \(x=2\), then \(x^2=4\). This statement is true.",
        r"**Option B**: \(2+2=5\). Therefore, this statement is false.",
        r"**Option C**: \(3-1=2\). This is correct.",
    ]
    end = r"Thus, the false proposition is \(\boxed{B}\)."
    text = "\n".join([*rows, end])
    assert [v.verify(k, text).equivalent for k in "ABC"] == [False, True, False]
    assert v.verify("B", "\n".join([rows[2], rows[0], rows[1], end])).equivalent is True
    assert v.verify("B", text.replace("This is correct.", "**Correct**.")).equivalent is True
    for bad in [
        text.replace("Option B", "Option A"), text.replace(rows[1], ""),
        text.replace("{B}", "{C}"), text.replace("false proposition", "true proposition"),
        text.replace("is true.", "is true. I withdraw this."),
        text.replace("is false.", "is correct. This is false."),
        text.replace("is true.", "is false. This is true."),
        text.replace("is true.", "is probably true."),
        text.replace("is false.", "is false. This is also false."),
        text.replace("is correct.", "is wrong. Correct."),
        text.replace("is true.", "is true if it rains."),
        text.replace("is true.", "is true. I choose C."),
        text.replace("then", "then choose this unless"),
        text.replace("This is correct.", "Sometimes true and sometimes false. Correct."),
        "To determine which statement is correct, we analyze each option:\n" + text,
        "Maybe.\n" + text, "Part II.\n" + text, text + " or A.",
    ]:
        assert v.verify("B", bad).equivalent is None, bad
    explained = text.replace("Therefore, this statement is false.", "Sometimes true and sometimes false. B is false.")
    assert v.verify("B", explained).equivalent is True
    heading = "To determine which statement is false, we evaluate each option step by step:"
    for framing in ["**Conclusion:**", "**Conclusion**:"]:
        conclusion = framing + r" The false statement is \(\boxed{B}\)."
        entire = "\n".join([heading, *rows, conclusion])
        assert v.verify("B", entire).equivalent is True
        assert v.verify("C", entire).equivalent is False
        for invalid in [entire.replace("false statement", "true statement"),
                        entire.replace("statement is false,", "statement is true,"),
                        entire.replace(rows[0], ""), entire.replace("{B}", "{C}"),
                        entire.replace("The false", "Maybe the false")]:
            assert v.verify("B", invalid).equivalent is None
        for edit in ["No.", "Not true.", "Forget this.", "I am not sure.", "Part II.",
                     "This is speculative.", "Question 3.", "I withdraw this.", "Correction:"]:
            altered = entire.replace("Option C**: ", "Option C**: " + edit + " ")
            assert v.verify("B", altered).equivalent is None, edit


@settings(max_examples=48, derandomize=True, deadline=None)
@given(st.permutations("ABCDE"), st.sampled_from("ABCDE"), st.sampled_from("ABCDE"), st.booleans())
def test_complete_option_review_requires_exactly_one_matching_judgment(order, selected, key, affirmative):
    grader = Verifier(completion=True, choices="ABCDE")
    reference = grader.prepare(key)
    rows = [f"Option {ch} is {'correct' if (ch == selected) == affirmative else 'incorrect'}." for ch in order]
    adjective = "correct" if affirmative else "incorrect"
    answer = rf"Thus, the {adjective} calculation is \(\boxed{{{selected}}}\)."
    text = "\n".join([*rows, answer])
    assert reference.verify(text).equivalent is (key == selected)
    for i in range(len(rows)):
        shortened = rows[:i] + rows[i+1:]
        assert reference.verify("\n".join([*shortened, answer])).equivalent is None
        reversed_judgment = f"Option {order[i]} is {'false' if (order[i] == selected) == affirmative else 'true'}."
        assert reference.verify("\n".join([*shortened, reversed_judgment, answer])).equivalent is None
    limited = Verifier(completion=True, choices="ABCDE", input_bytes=32).verify(key, text)
    assert (limited.status, limited.side) == ("resource_limit_exceeded", "actual")


@pytest.mark.parametrize("frame", ["Thus, ", "**Conclusion:** ", "After checking all options, ",
                                   "Checking the choices, "])
def test_named_punctuated_ballots_and_exact_wrapped_verdicts(frame):
    grader = Verifier(completion=True, choices="BCXZ")
    rows = [
        r"Option B. \(2+2=4\). This statement is **true**.",
        r"Statement (C) — \(2+2=5\). Verdict: _false_.",
        r"**Proposition X.** \(3+3=6\). Therefore, this is true.",
        "Option (Z) is **true**.",
    ]
    end = frame + r"the false proposition is \(\boxed{C}\)."
    text = "\n".join([*rows, end])
    assert [grader.verify(key, text).equivalent for key in "BCXZ"] == [False, True, False, False]
    permuted = "\n".join([rows[3], rows[1], rows[0], rows[2], end])
    assert grader.prepare("C").verify(permuted).equivalent is True
    for bad in [
        text.replace(rows[0] + "\n", ""),
        text.replace(rows[2], rows[1]),
        text.replace("Option B.", "B."),
        text.replace("Option B.", "Option B.2"),
        text.replace("Statement (C) —", "Statement (C) —bad"),
        text.replace("Statement (C)", "Statement (CZ)"),
        text.replace("_false_", "_false"),
        text.replace("_false_", "_not true_"),
        text.replace("_false_.", "_false_ if x>0."),
        text.replace("_false_.", "_false_. This statement is true."),
        text.replace("_false_.", "_false_. I choose X."),
        text.replace("_false_", "_true_"),
        text.replace("**true**", "**false**"),
        text.replace("Verdict: _false_.", ""),
        text.replace("Verdict: _false_.", "Option B is false."),
        text.replace("{C}", "{B}"),
        text.replace("false proposition", "true proposition"),
        "For example:\n" + text,
        "Part II.\n" + text,
        text.replace("\n" + end, "\nOption A is true.\n" + end),
        text.replace("\n" + end, "\nI withdraw this.\n" + end),
        text + " or X.",
    ]:
        assert grader.verify("C", bad).equivalent is None, bad
    assert Verifier(choices="BCXZ").verify("C", text).equivalent is None
    assert Verifier(completion=True).verify("C", text).equivalent is None


@pytest.mark.parametrize("frame", ["After checking all options, ", "After evaluating all options, ",
                                   "Checking the choices, ", "**Conclusion:** "])
@pytest.mark.parametrize("criterion", ["true statement", "false statement", "correct proposition",
                                      "incorrect calculation"])
def test_framed_truth_criterion_cannot_bypass_ballot_or_history(frame, criterion):
    grader = Verifier(completion=True, choices="ABCD")
    end = frame + "the " + criterion + r" is \(\boxed{B}\)."
    for prior in ("", "We checked.\n", "Option A is true.\nOption B is false.\n"):
        assert grader.verify("B", prior + end).equivalent is None
    for payload in ["A", "(A)", r"\(A\)", "**A**"]:
        earlier = "π checked。" + frame + "the " + criterion + " is " + payload + "."
        for later in (r"Final answer: \boxed{B}", "Final answer: B", r"\boxed{B}"):
            text = earlier + "\nWe checked the arithmetic.\n" + later
            assert grader.verify("B", text).equivalent is None, text
    # The ordinary already-supported framed answer keeps its distinct role.
    ordinary = r"After checking all options, the correct answer is \(\boxed{B}\)."
    assert grader.verify("B", ordinary).equivalent is True


@pytest.mark.parametrize("lead", [
    "I choose option", "So, we selected choice", "I picked choice", "My final pick is",
    "Our final selection was", "The only correct option is", "The unique correct choice is",
])
def test_terminal_personal_selection_has_a_role_and_uses_the_whole_label(lead):
    v = Verifier(completion=True, choices="ACH")
    for field in ["A", "(A)", r"\boxed{A}", r"\(\boxed{\text{A}}\)", r"$\mathrm{A}$"]:
        line = f"{lead} {field}."
        text = "π was computed.\n" + line
        assert [v.prepare(k).verify(text).equivalent for k in "ACH"] == [True, False, False]
        assert Verifier(choices="ACH").verify("A", line).equivalent is None
        assert Verifier(completion=True).verify("A", line).equivalent is None
        assert v.verify("A", line + " Or H.").equivalent is None
        conflict = f"{lead} C.\nSome more work.\nFinal answer: A."
        assert v.verify("A", conflict).equivalent is None
    bad = f"π was computed.\n{lead} Z."
    result = v.verify("A", bad)
    assert result.equivalent is None
    assert (result.side, result.offset) == ("actual", bad.encode().index(b"Z"))


def test_selection_in_a_conditional_example_or_another_mathematical_role_is_ambiguous():
    v = Verifier(completion=True, choices="ABCD")
    for prior in [
        "Part II.", "If this is allowed:", "No.", "What follows is false.", "I withdraw this.",
        "A.", "Consider option A.", "I chose option C.\nWe calculate.", "For example:",
        "Do not submit this.\nWe calculate.", "I am not sure.\nMore work.", "Example follows.",
    ]:
        for field in ("B.", r"\boxed{B}."):
            assert v.verify("B", prior + "\nI choose option " + field).equivalent is None, prior
    for last in [
        "I choose B.", "I chose the variable B.", "My final pick might be B.",
        "My final choice is not B.", "We select choice B?", "I choose option B if x=2.",
        r"I choose option \boxed{B}+1.", r"I choose option \boxed{B} or A.",
        r"Part 2: We selected choice \boxed{B}.", r"I choose option 3\boxed{B}.",
        "I choose option choice B.", "I choose option B and C.", "We select option\nB.",
    ]:
        assert v.verify("B", last).equivalent is None, last


@pytest.mark.parametrize("opening", ["Let's analyze each option:", "Let's evaluate each option:"])
def test_bare_option_ordinals_require_an_explicit_review_and_unique_judgments(opening):
    v = Verifier(completion=True, choices="ADZ")
    rows = [
        r"(D) \(1+1=2\). This statement is true.",
        r"A. \(2+2=5\). Verdict: **false**.",
        r"Z. \(3+3=6\). Verdict: true.",
    ]
    end = r"Thus, the incorrect statement is \boxed{A}."
    body = "\n".join(rows + [end])
    assert [v.verify(k, opening + "\n" + body).equivalent for k in "ADZ"] == [True, False, False]
    for lead in ["", "For example:", "Let's analyze each statement:", "Let's analyze each option if x > 0:"]:
        assert v.verify("A", lead + "\n" + body).equivalent is None
    for disclaimer in ("I am not convinced.", "I will lie.", "I am guessing.", "We might be wrong."):
        marked = body.replace("Verdict: **false**.", f"{disclaimer} Verdict: **false**.")
        assert v.verify("A", opening + "\n" + marked).equivalent is None
    for bad in [rows[:-1], rows * 2, rows[:1] + rows[2:], [*rows, "Do not rely on this."]]:
        assert v.verify("A", "\n".join([opening, *bad, end])).equivalent is None


def test_a_personal_selection_cannot_be_scoped_by_unrecognized_prose():
    v = Verifier(completion=True, choices="ABC")
    for intro in ["I will lie.", "Here is a bad selection.", "As a joke.", "One possibility."]:
        assert v.verify("A", intro + "\nWe checked the result.\nI choose option A.").equivalent is None


def test_work_in_a_row_may_support_an_unqualified_judgment():
    v = Verifier(completion=True, choices="AB")
    for work in [r"Counterexample: \(2+2=4\).", r"Compute the approximate values: \(3.14\)."]:
        record = f"Option A: {work} Therefore, A is false.\nOption B is true."
        text = record + "\n" + r"Thus, the incorrect calculation is \(\boxed{A}\)."
        assert v.verify("A", text).equivalent is True
        assert v.verify("B", text).equivalent is False


def _derived_choice(equation, symbol="x", value="3", repeat=False):
    rows = [rf"\[{equation} \implies {symbol}={value}\]"]
    if repeat:
        rows.append(rf"\[{symbol}={value}\]")
    rows.append(rf"The value of \({symbol}\) is \boxed{{B}}.")
    return "\n".join(rows)


@pytest.mark.parametrize("subject,value,consistent,conflicting", [
    ("x", "3", "x^2=9", "x^2=4"),
    ("a", "-2", r"\frac{a+4}{a-2}=-1/2", r"\frac{a+4}{a-2}=1/2"),
    ("y", r"\sqrt{3}", "y^2+2=5", "y^2+2=6"),
    ("T", "3", "T^2=9", "T^2=4"),
    ("n", "3", r"2^n=8", r"2^n=4"),
    (r"\alpha", "2", r"\sqrt{\alpha+2}=2", r"\sqrt{\alpha+2}=4"),
    ("t", "4", r"\ln t=2\ln 2", r"\ln t=3\ln 2"),
    ("z", "-2", r"z\cos(\pi)=2", r"z\cos(\pi)=3"),
    ("xy", "11", "12xy=132", "12xy=131"),
    ("a_3", "7", "3a_3=21", "3a_3=20"),
])
def test_choice_deductions_use_the_submitted_value(subject, value, consistent, conflicting):
    v = Verifier(completion=True, choices="ABC")
    for repeat in (False, True):
        good = _derived_choice(consistent, subject, value, repeat)
        bad = _derived_choice(conflicting, subject, value, repeat)
        for key in "ABC":
            assert v.verify(key, good).equivalent is (key == "B")
            assert v.verify(key, bad).equivalent is None
            assert v.prepare(key).verify(good.replace("{B}", "{C}")).equivalent is (key == "C")


def test_choices_do_not_erase_singularities_or_conflicting_prior_deductions():
    v = Verifier(completion=True, choices="ABC")
    for eq in [r"\frac{x-3}{x-3}=1", "1/(x-3)=0", "0*(x-3)^(-1)=0",
               r"\sqrt{x-4}=0", "(x-3)^0=1", r"\ln(x-3)=0",
               "x(2)=6", "x(y)=2", "a=2", "3=3", "0*x=0", "x^2+y^2=1",
               r"x^2=9 \implies 2x^2=17", r"x^2=8 \implies 2x=6"]:
        for repeat in (False, True):
            text = _derived_choice(eq, repeat=repeat)
            assert v.verify("B", text).equivalent is None, text
            assert v.verify("A", text).equivalent is None, text
    for prior in ["x=3", "(x)=3", r"\left(x\right)=3", "3=x", "3=(x)", "2x=6", "1+2=x"]:
        first = rf"\[x^2=4 \Rightarrow {prior}\]"
        text = first + "\n" + r"\[x=3\]" + "\n" + r"The value of \(x\) is \boxed{B}."
        assert v.verify("B", text).equivalent is None, prior


def test_choice_deductions_share_syntax_and_arithmetic_limits():
    text = _derived_choice(r"\frac{(x^2+7)}{x+1}=4")
    assert Verifier(choices="ABC", completion=True).verify("B", text).equivalent is True
    for limits in [dict(tokens=8), dict(bits=3), dict(work=2), dict(depth=1)]:
        v = Verifier(choices="ABC", completion=True, **limits)
        assert v.verify("B", text).status == "resource_limit_exceeded", limits


def test_unlabelled_measurements_require_a_single_object_and_role():
    v = Verifier(choices="ABC", completion=True)
    finish = "\n" + r"\[r=5\]" + "\n" + r"The radius of the circle is \boxed{B}."
    good = r"We calculate the radius \(r\) of the circle \(P\)."
    assert v.verify("B", good + finish).equivalent is True
    for bad in [good + r" Consider the circle \(Q\).",
                good + r" Consider the circle \(P_1\).",
                good + " Consider another circle.",
                good + " Consider the two CIRCLES.",
                good + " Consider circle2.",
                good + r" The diameter \(r\) is known.",
                r"We use radius \(r\). Now calculate the radius of the circle.",
                r"The diameter \(r\) is given. The radius of the circle is:",
                r"We compute the radius \(r\) of the circle \(P\) and \(Q\)."]:
        assert v.verify("B", bad + finish).equivalent is None, bad
    mixed = "\n".join([r"The cube's volume is given by \(v=2\).",
                       "We calculate the volume of the sphere.", r"\[v=2\]",
                       r"The volume of the sphere is \boxed{B}."])
    assert v.verify("B", mixed).equivalent is None


def test_eccentricity_formula_names_the_symbol_without_choosing_the_letter():
    v = Verifier(choices="ABC", completion=True)
    lead = r"Consider the hyperbola \(\frac{x^2}{a^2}-\frac{y^2}{b^2}=1\)."
    formula = r"The eccentricity \(e\) is given by \(e=\frac{c}{a}\)."
    finish = [r"\[e=\frac{6}{4}=\frac{3}{2}\]", r"The eccentricity of the hyperbola is \boxed{B}."]
    text = "\n".join([lead, formula, *finish])
    assert [v.verify(k, text).equivalent for k in "ABC"] == [False, True, False]
    assert v.prepare("C").verify(text.replace("{B}", "{C}")).equivalent is True
    for conflict in [r"Consider the ellipse.", r"Consider the hyperbola \(P_1\).",
                     r"Consider the hyperbola (left).", r"Consider the hyperbola \(Q\).",
                     r"Consider the hyperbolas \(P\) and \(Q\).",
                     r"We examine equations for hyperbolas \(P\) and \(Q\).",
                     "Consider a second hyperbola.", r"Consider the hyperbola \(x^2+y^2=1\).",
                     r"The diameter \(e\) is given.", r"I also choose A.", r"An example only."]:
        assert v.verify("B", conflict + "\n" + text).equivalent is None, conflict
    for bad in [formula.replace(r"\(e\)", r"\(s\)"), formula.replace("e=", "s="),
                formula.replace(r"\frac{c}{a}", "c/0"),
                formula.replace("The eccentricity", "The parabola's eccentricity")]:
        assert v.verify("B", "\n".join([lead, bad, *finish])).equivalent is None, bad
    for pair in [("hyperbola (left)", "hyperbola (right)"),
                 ("hyperbola h1", "hyperbola h2"),
                 ("hyperbola p", "hyperbola q")]:
        opening = f"Consider the {pair[0]}. Consider the {pair[1]}."
        assert v.verify("B", "\n".join([opening, formula, *finish])).equivalent is None
    for intro in ["We consider a hyperbola. We draw a hyperbola.",
                  r"Consider the hyperbola \(x^2+y^2=1\)."]:
        assert v.verify("B", "\n".join([intro, formula, *finish])).equivalent is None

@pytest.mark.parametrize("claim", [
    r"The possible values of \(x\) are 3 or 5.",
    r"The possible values of \(x^2+1\) are 1 or 5.",
    r"The possible values of \(x-y\) are -3 or 4.5.",
    r"Thus, the possible values of \(a_n\) are \(\frac{1}{2}\) or -3.",
    r"The possible values of \(x\) are -3/2 or 5/7.",
    r"The possible values of \(x\) are \(2\sqrt{3}\) or 1.",
    "The possible lengths of the base are 3 or 5.",
    "The possible lengths of the other side are 3 or 4.5.",
    "The possible lengths of the diagonal of the rectangle are 3 or 5.",
])
def test_explicit_choice_can_follow_two_independent_scalar_possibilities(claim):
    v = Verifier(completion=True, choices="ABC")
    text = claim + r" Therefore, the correct answer is \(\boxed{B}\)."
    assert [v.prepare(k).verify(text).equivalent for k in "ABC"] == [False, True, False]
    assert Verifier(completion=True).verify("B", text).equivalent is None
    assert Verifier(choices="ABC").verify("B", text).equivalent is None
    for lead in ["For example:", "Part II:", "Do not submit this.", "I choose option C.", "Answer: A."]:
        assert v.verify("B", lead + "\n" + text).equivalent is None
    assert v.verify("B", text + " or C.").equivalent is None
    assert v.verify("B", text.replace("{B}", "{B or C}")).equivalent is None
    limited = Verifier(completion=True, choices="ABC", input_bytes=64)
    assert limited.verify("B", " " * 65 + text).status == "resource_limit_exceeded"


@pytest.mark.parametrize("claim", [
    r"The possible values of x are 3 or 5.",
    r"The possible values of \(x\) are 3 or 5 or 7.",
    r"The possible values of \(x\) are 3 or maybe 5.",
    r"The possible values of \(x\) are 3 or B.",
    r"The possible values of \(x\) are 3 or \(y\).",
    r"The possible values of \(x\) are 3 or \(5+\).",
    r"The possible values of \(x\) are 3 or 1/0.",
    r"The possible values of \(x\) are 3 or \(\frac{1}{0}\).",
    r"The possible values of \(\somecommand{x}\) are 3 or 5.",
    r"The possible values of \(\text{random text}\) are 3 or 5.",
    r"The possible values of \(x\) are 3 or \(\infty\).",
    r"The possible values of \(x\) are 3 or \((1,2)\).",
    r"The possible values of \(x\) are 3,4 or 5.",
    r"The result is 3 or 5.",
    r"The possible results of \(x\) are 3 or 5.",
    "The possible lengths of an unrelated answer are 3 or 5.",
    "The possible lengths of the base and the side are 3 or 5.",
    "The possible lengths of the other answer are 3 or 5.",
    r"The possible lengths of the base are 3 or \(r\).",
])
def test_scalar_possibility_grammar_requires_two_complete_finite_operands_and_mathematical_subject(claim):
    v = Verifier(completion=True, choices="ABC")
    assert v.verify("B", claim + r" Therefore, the correct answer is \boxed{B}.").equivalent is None


@pytest.mark.parametrize("claim", [
    r"The function \(f(x)\) is even but not odd.",
    r"The function \(f(x)=1\) is an even function but not an odd function.",
    r"The function is odd but not even.",
    r"The sequence \(a_n\) is an arithmetic sequence but not a geometric sequence.",
    r"The sequence is a geometric sequence but not an arithmetic sequence.",
])
def test_explicit_choice_can_follow_exact_opposed_mathematical_properties(claim):
    v = Verifier(completion=True, choices="ABC")
    text = claim + r" Therefore, the correct answer is \boxed{B}."
    assert [v.verify(k, text).equivalent for k in "ABC"] == [False, True, False]
    for lead in ["For example:", "Part II:", "Do not submit this.", "I choose option C."]:
        assert v.verify("B", lead + "\n" + text).equivalent is None


@pytest.mark.parametrize("claim", [
    "The result is even but not odd.",
    "The function is even but not confirmed odd.",
    "The function of this answer is even but not odd.",
    r"The function \(\text{random text}\) is even but not odd.",
    "The sequence may be geometric but not arithmetic.",
    "The function is even but not odd if x=2.",
])
def test_opposed_property_is_not_a_general_negation_exception(claim):
    v = Verifier(completion=True, choices="ABC")
    assert v.verify("B", claim + r" Therefore, the correct answer is \boxed{B}.").equivalent is None


def test_choice_modifiers_cannot_hide_an_earlier_selection_or_qualification():
    grade = Verifier(choices="ABC", completion=True)
    prompt = r"Given \(x^2-8x+15=0\), factor the equation." + "\n"
    result = r"\[(x-3)(x-5)=0\]" + "\n"
    conclusion = r"The possible values of \(x\) are 3 or 5. The correct answer is \boxed{B}."
    key = grade.prepare("B")
    assert key.verify(prompt + result + conclusion).equivalent is True
    assert key.verify(prompt + result + conclusion.replace("{B}", "{C}")).equivalent is False
    for extra in [
        "The correct one is Z.", "I choose A.", "Exercise 2.", "Pending confirmation.",
        "We withdrew the previous result.", "For instance:", "Check if this is permitted:",
        "When the condition holds:", r"When \(y=1\):", "Under this condition:",
        "The following is an unendorsed solution.", "This is a template.", "Here is a mock solution.",
        "We cannot determine a solution.", "None of the above.", "This is a possibility.",
        "Neither.", "c.", "🚫", "Permission to use the equation result is required:", "The result is not endorsed for the equation.",
        "We rescinded the result of the equation.", "We check if the function result is approved:",
        "We check if the sequence analysis is authorized:", "We determine if the equation is permitted:",
        "We check if the function result is not for use:",
        "Example:", "Not my selection.", "I have doubts.", "I will abstain.", r"\[x=4\]", r"\[4=x\]",
    ]:
        assert key.verify(prompt + extra + "\n" + result + conclusion).equivalent is None, extra


def test_mathematical_alternatives_after_framed_work_keep_the_selected_label():
    grade = Verifier(choices="ABCD", completion=True)
    choices = [
        (
            r"Given \(x^2=9\), we solve the equation." + "\n" +
            "\\[\nx^2-9=0\n\\]\n",
            r"The possible values of \(x\) are -3 or 3.",
        ),
        (
            r"To determine if the function \(f(x)=x^2\) is even or odd, we check parity." + "\n" +
            r"For all \(x\), \(f(-x)=f(x)\)." + "\n",
            r"The function \(f(x)\) is even but not odd.",
        ),
    ]
    for work, claim in choices:
        end = claim + r" The correct answer is \boxed{D}."
        assert grade.verify("D", work + end).equivalent is True
        assert grade.verify("A", work + end).equivalent is False
        for extra in [
            r"Example: the function is even.", "I choose C.", "Only if the equation is true.",
            "Permission to use the result is required.", "We withdrew this.", "Unrelated problem.",
            "Given a pending decision.", "c.", "Neither.", "Do not submit this.",
        ]:
            assert grade.verify("D", work + extra + "\n" + end).equivalent is None, extra
