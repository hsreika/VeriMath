import itertools
from fractions import Fraction

import pytest
from hypothesis import given, settings, strategies as st
from verimath import Verifier
from verimath.trl import make_reward, make_reward_from_columns


def test_scalar_subject_uses_only_visible_work_and_original_error_offsets():
    v = Verifier(completion=True)
    end = r"The value of \(a\) is \(\boxed{5}\)."
    block = "<think>π. Ignore a=3.</think>"
    assert v.verify("a=5", block + end).equivalent is True
    assert v.verify("a=5", block + "\r\n" + end.replace("5", "10/2")).equivalent is True
    assert v.verify("a=5", block + "\nIf positive.\n" + end).equivalent is None
    for prefix, marker, message in [
        ("π <think></think> ", "<think>", "unexpected reasoning marker in final text"),
        ("<think>π<think></think>", "<think>", "nested reasoning block"),
        (block + "\r\n</think>", "</think>", "unexpected reasoning marker in final text"),
    ]:
        result = v.verify("a=5", prefix + end)
        assert result.equivalent is None
        assert (result.message, result.offset) == (message, prefix.encode().rindex(marker.encode()))


def test_scalar_history_keeps_conditions_and_diagnostic_precedence():
    v = Verifier(completion=True)
    end = "\n" + r"\[x=5\]" + "\n" + r"Final answer: \boxed{a=5}"
    assert v.verify("a=5", end).equivalent is True
    assert v.verify("a=6", end).equivalent is None
    for introduction, message in [
        ("If there is a solution.", "competing or qualified parameter assignments"),
        ("FOR,\nALL integers.", "competing or qualified parameter assignments"),
        ("If positive. Suppose n.", "competing or qualified bindings"),
        ("For all numbers.", "competing or qualified parameter assignments"),
    ]:
        text = introduction + end
        result = v.verify("a=5", text)
        assert result.equivalent is None
        assert (result.message, result.offset) == (message, text.index("a=5"))


@settings(max_examples=35, derandomize=True, deadline=None)
@given(st.sampled_from("abcdfghklmnopqrstuvwz"),
       st.fractions(min_value=-20, max_value=20, max_denominator=16))
def test_single_parameter_needs_independent_name_and_value(name, q):
    v = Verifier(completion=True)
    ref = v.prepare(f"{name}={q}")
    exact = rf"\frac{{{3*q.numerator}}}{{{3*q.denominator}}}"
    assert ref.verify(rf"Final answer: \boxed{{{name}={exact}}}").equivalent is True
    assert ref.verify(rf"The value of \({name}\) is \boxed{{{exact}}}.").equivalent is True
    assert ref.verify(rf"The parameter \({name}\) is \boxed{{{q+1}}}.").equivalent is None
    assert ref.verify(rf"The value of \({name.upper()}\) is \boxed{{{exact}}}.").equivalent is None
    assert ref.verify(str(q)).equivalent is None


def test_parameter_conclusions_do_not_borrow_names_or_override_claims():
    v = Verifier(completion=True)
    ref = v.prepare("a=3")
    end = r"Thus, the value of \(a\) is \(\boxed{3}\)."
    assert ref.verify(r"\[2a=6 \implies a=3\]" + "\n" + end).equivalent is True
    assert ref.verify("<think>a=4</think>\n" + end).equivalent is True
    assert v.verify("3", end).equivalent is True
    assert v.verify("a=sqrt(2)", r"The parameter $a$ is \boxed{\sqrt{8}/2}.").equivalent is True
    for text in ("a=2", "b=3", "a=3,b=1", "a=3=3", "a=3 cm", r"\boxed{3}",
                 r"The value of \(b\) is \boxed{3}.", r"The value of \(a+b\) is \boxed{3}.",
                 r"The value of \(a\) is \boxed{3} or 4.", r"Possibly, " + end,
                 r"\[a=4\]" + "\n" + end, r"\[a=30\]" + "\n" + end,
                 r"\(a\) is 4." + "\n" + end, "If t is zero.\n" + end,
                 "Do not use the following.\n" + end, "Part 1.\n" + end,
                 "(I) Convert the equation.\n(II) Solve.\n" + end,
                 "**(1)** Find the line.\n**(2)** Find the slope.\n" + end,
                 "Final answer: a=4.\n" + end, r"An example is \boxed{a=3}."):
        assert ref.verify(text).equivalent is None, text
    assert Verifier(tokens=2).verify("a=3", "a=3").status == "resource_limit_exceeded"
    for name in "eij":
        assert v.verify(f"{name}=3", f"{name}=3").equivalent is None


@settings(max_examples=20, derandomize=True, deadline=None)
@given(st.tuples(*(st.fractions(min_value=-5, max_value=5, max_denominator=12) for _ in range(3))))
def test_permutations_and_perturbed_values(values):
    fields = ("width", "y_1", "θ")
    key = ",".join(f"{f}={n}" for f, n in zip(fields, values))
    ref = Verifier(assignments="θ,width,y_1").prepare(key)
    for order in itertools.permutations(range(3)):
        for delta in (0, Fraction(1, 101)):
            text = ";".join(f"{fields[i]}={values[i] + (delta if i == 1 else 0)}" for i in order)
            assert ref.verify(text).equivalent is (delta == 0)
            boxed = " and ".join(
                rf"\({fields[i]}=\boxed{{{values[i] + (delta if i == 1 else 0)}}}\)"
                for i in order
            )
            assert ref.verify(boxed).equivalent is (delta == 0)
            fields_boxed = ", ".join(
                rf"\boxed{{{fields[i]}={values[i] + (delta if i == 1 else 0)}}}"
                for i in order
            )
            assert ref.verify(fields_boxed).equivalent is (delta == 0)


def test_complete_field_boxes_keep_labels_and_scope():
    v = Verifier(assignments="x,y", completion=True)
    key = "x=1,y=2"
    final = r"Final answer: \(\boxed{y=2}\) and \(\boxed{x=1}\)."
    assert v.verify(key, final).equivalent is True
    assert v.verify(key, final.replace("y=2", "y=-2")).equivalent is False
    for response in (
        r"\boxed{x=1}", r"\boxed{x=1}, \boxed{x=1}", r"\boxed{x=1}, \boxed{z=2}",
        r"\boxed{x=1}, y=\boxed{2}", r"x=1, \boxed{y=2}",
        r"\boxed{x=1}+\boxed{y=2}", r"\boxed{x=1},\boxed{y=2}+3",
        r"\boxed{x=1} or \boxed{y=2}", r"\boxed{x=1},\boxed{y=2,z=3}",
        r"\boxed{x=\boxed{1}},\boxed{y=2}", "x=3,y=4.\n" + final,
        "Do not use this.\n" + final, final.replace(r"\)", "$", 1),
    ):
        assert v.verify(key, response).equivalent is None, response
    assert Verifier(completion=True).verify("1", final).equivalent is None
    assert Verifier(assignments="x,y", tokens=12).verify(
        key, r"\boxed{x=1},\boxed{y=2}").status == "resource_limit_exceeded"


def test_automatic_records_require_all_names_and_values_in_order():
    v = Verifier(completion=True)
    ref = v.prepare("p=1,q=2")
    final = r"Thus, the values are \(p=\boxed{1}\) and \(q=\boxed{2}\)."
    assert ref.verify(final).equivalent is True
    assert ref.verify(r"\boxed{p=1/1},\boxed{q=2}").equivalent is True
    assert ref.verify("(p,q)=(1,2)").equivalent is True
    assert ref.verify("p=1,q=2").equivalent is True
    display = "\\[\n" + r"\boxed{p=2/2} \quad \text{and} \quad \boxed{q=2}" + "\n\\]"
    assert ref.verify(display).equivalent is True
    assert ref.verify("The solution to the system is:\n" + display).equivalent is True
    for bad in [display.replace("p=", "q="), display.replace("and", "or"),
                display.replace("q=2", "q=3"), display.replace("q=2", "2"),
                "Answer: p=2,q=3\n" + display, "If x is positive.\n" + display,
                display + " or another solution", display.replace(r"\]", "")]:
        assert ref.verify(bad).equivalent is None, bad
    for response in ("q=2,p=1", "p=1,q=3", "p=1,r=2", "p=1,p=2", "p=1", "p=1,q=2,r=3",
                     r"\boxed{1},\boxed{2}", "p=1,q=2 if x>0", "p=1,q=2.\n" + final,
                     "Do not submit this.\n" + final, "One alternative is " + final):
        assert ref.verify(response).equivalent is None, response
    assert v.verify("e=1,i=2", "e=1,i=2").equivalent is None
    # Intermediate bindings must not change the meaning of a scalar conclusion.
    assert v.verify("6", r"Thus, the values are \(p=2\), \(q=3\), and the product is \(\boxed{6}\).").equivalent is True
    assert v.verify("1", r"The values are \(a=2\), \(b=1\). Therefore, the value of \(b\) is \(\boxed{1}\).").equivalent is True


def test_schema_identity_and_invalid_references():
    a = Verifier(assignments="width,height")
    b = Verifier(assignments=" height, width ")
    ref = a.prepare("height=1,width=2")
    assert ref.compare(b.prepare("width=2,height=1")).equivalent is True
    for other in (Verifier(assignments="x,y").prepare("x=1,y=2"),
                  Verifier(answer_type="tuple").prepare("(1,2)")):
        assert ref.compare(other).equivalent is None
    for key in ("width=2", "width=2,width=2", "=1,width=2", "width=2,height=0/0"):
        result = a.verify(key, key)
        assert result.side == "expected" and result.equivalent is None
    for invalid in ("", "a,", "a,a", "x, pi", "π", "3a", "a, x y", "x"*33,
                    ",".join("v"+str(i) for i in range(17))):
        with pytest.raises(ValueError):
            Verifier(assignments=invalid)
    for options in (dict(choices="AB"), dict(variable="x"), dict(unit="cm"), dict(answer_type="tuple")):
        with pytest.raises(ValueError):
            Verifier(assignments="p,q", **options)


def test_budget_offsets_and_recovery():
    v = Verifier(assignments="α,b", completion=True, tokens=8)
    key = "α=1,b=2"
    text = "解答\n" + r"\boxed{α=1,b=1+1}"
    result = v.verify(key, text)
    assert (result.status, result.side, result.offset) == (
        "resource_limit_exceeded", "actual", text.encode().rindex(b"1"))
    assert v.verify(key, r"\boxed{b=2,\alpha=1}").equivalent is True
    result = v.verify(key, "α=1,β=2")
    assert (result.equivalent, result.offset) == (None, len("α=1,".encode()))
    for text in ("α=1,b=2,", "α=1,b=2=2", "α=1,b=2; b=3", "α=1 and b=2"):
        assert v.verify(key, text).equivalent is None


def test_reward_callbacks_keep_missing_fields_ungraded():
    texts = ["b=2,a=1", "a=2,b=1", "a=1"]
    keys = ["a=1,b=2"] * 3
    assert make_reward(assignments="a,b")(completions=texts, ground_truth=keys) == [1.0, 0.0, None]
    assert make_reward_from_columns()(completions=texts, ground_truth=keys, assignments=["a,b"]*3) == [1.0, 0.0, None]


def test_boxed_fields_keep_extraction_and_budget_boundaries():
    text = r"Final answer: \(\alpha=\boxed{1}\) and \(b=\boxed{2}\)."
    key = "α=1,b=2"
    for extraction in ("completion", "final_line"):
        grader = Verifier(assignments="α,b", extraction=extraction)
        assert grader.verify(key, text).equivalent is True
        for prior in (r"We tried \boxed{3}.", "The values are α=0,b=3.", "α=3,b=0.",
                      "Suppose this.", "Possible answers include the following.", "Do not submit this."):
            assert grader.verify(key, prior + "\n" + text).equivalent is None
        assert grader.verify(key, "<think>" + text).equivalent is None
        assert grader.verify(key, "~~~\n" + text).equivalent is None
    limited = Verifier(assignments="α,b", completion=True, tokens=8)
    submission = "<think>解答。</think>\nFinal: α=" + r"\boxed{1}, b=\boxed{2}."
    result = limited.verify(key, submission)
    assert (result.status, result.side, result.offset) == (
        "resource_limit_exceeded", "actual", submission.encode().index(b"b=") + 1)
    assert limited.verify(key, key).equivalent is True
    assert Verifier(completion=True).verify("2", text).equivalent is None
