"""Exact grading under question-declared percent and ratio scales."""
from fractions import Fraction
import json
import subprocess
import sys

from verimath import Verifier, verify
from verimath.trl import make_reward_from_columns


def test_marked_percentages_need_two_units_and_share_exact_limits():
    auto = Verifier()
    for n in (-731, 0, 13, 100, 427):
        ref = auto.prepare(rf"\frac{{{n}}}{{4}}\%")
        assert ref.compare(auto.prepare(f"{n/4:.2f} percent")).equivalent is True
        assert ref.verify(f"{(n+1)/4:.2f}%").equivalent is False
        assert ref.verify(str(Fraction(n, 400))).equivalent is None
        assert ref.verify(f"{n/4:.2f}°").equivalent is None
    assert Verifier(tokens=2).verify("1%", "1%").equivalent is True
    assert Verifier(tokens=1).verify("1%", "1%").status == "resource_limit_exceeded"
    assert Verifier(bits=4).verify("1%", "1024%").status == "resource_limit_exceeded"
    text = "<think>π</think>\nA rounded estimate follows.\n" + r"Final answer: \boxed{1\%}"
    res = Verifier(completion=True).verify("1%", text)
    assert (res.side, res.offset) == ("actual", text.encode().rindex(b"1"))


def test_scale_comes_from_the_question():
    pct = Verifier(unit="percent", completion=True)
    ratio = Verifier(unit="ratio", completion=True)
    for grader, expected in [(pct, "35"), (ratio, "7/20")]:
        for text in ["35%", r"35\%", "35 percent", "35％", r"$\boxed{35}\%$",
                     r"The answer is \(\boxed{35}\)％.", r"35\,\text{\%}"]:
            assert grader.verify(expected, text).equivalent is True, text
    assert pct.verify(r"35\%", "0.35").equivalent is False
    assert ratio.verify(r"35\%", "35").equivalent is False
    assert verify(".35", "35%").equivalent is None
    for text in ["3 + 4%", "50% of 70", "35%%", r"\boxed{35%}\%", "35% + 0"]:
        assert pct.verify("35", text).equivalent is None, text
    assert ratio.verify("0", "0 kg").equivalent is False


def test_percentage_point_and_ratio_tolerances():
    for unit, allowed in [("percent", ".05"), ("ratio", ".0005")]:
        prepared = Verifier(unit=unit, abs_tol=allowed).prepare("35%")
        assert prepared.verify("35.05%").equivalent is True
        assert prepared.verify("34.94999999999999999999%").equivalent is False
    assert Verifier(unit="ratio").verify("pi/100", "pi%").equivalent is True
    require = Verifier(unit="percent", require_unit=True)
    assert require.verify("35", "35").status == "inconclusive"
    assert require.verify("35", "35 percent").equivalent is True
    for n in [-175, -1, 0, 1, 137]:
        ratio = Verifier(unit="ratio")
        exact = Fraction(n, 700)
        assert ratio.verify(str(exact), f"{n}/7 %").equivalent is True
        assert ratio.verify(str(exact), f"{n + 1}/7 %").equivalent is False
    # Ambiguous slash placement shares the existing quantity grammar.
    assert ratio.verify("1/200", r"1/2\%").equivalent is None


def test_percent_policies_in_a_mixed_rollout_and_dataset():
    keys = [r"35\%", r"20\%", "0.2", "20", "35"]
    answers = ["35", ".2", "20%", ".2", "35 or 0.35"]
    units = ["percent", "ratio", "ratio", "%", "percent"]
    assert make_reward_from_columns()(answers, keys, unit=units) == [1.0, 1.0, 1.0, 0.0, None]
    payload = "\n".join(json.dumps(dict(expected=k, actual=a, unit=u))
                        for k, a, u in zip(keys, answers, units, strict=True))
    run = subprocess.run([sys.executable, "-Im", "verimath", "batch"], input=payload,
                         text=True, capture_output=True, check=True)
    statuses = [json.loads(line)["result"]["status"] for line in run.stdout.splitlines()]
    assert statuses[:4] == ["equivalent"] * 3 + ["not_equivalent"]
    assert statuses[4] not in {"equivalent", "not_equivalent"}


def test_percent_history_checks_every_link_before_comparing_the_key():
    for mode in ("completion", "final_line"):
        for unit, key, miss in [(None, "35%", "36%"), ("percent", "35", "36"),
                                ("ratio", "7/20", "9/25")]:
            verifier = Verifier(extraction=mode, **({"unit": unit} if unit else {}))
            for end in [r"35\%", key]:
                final = "\n" + rf"Final answer: \boxed{{{end}}}"
                for prior in [
                    r"\[7/20 = 35\%\]", "$0.35 = 35 percent$.",
                    "\\[\r\n" + r"(1-.65) \times 100\% = 35％" + "\r\n\\]",
                    r"\[\frac{7}{20} = 0.35 = 35\%\]",
                    "Given a rate of 12%, we calculate the requested percentage.",
                    "<think>36% or 35%?</think>\n" + r"\[35\%\]",
                ]:
                    assert verifier.verify(key, prior + final).equivalent is True, prior
                    assert verifier.verify(miss, prior + final).equivalent is False, prior
                for prior in [
                    r"\[36\%\]", r"\[35\% = 36\% = 35\%\]",
                    r"\[35=35\%\]", r"\[0.35 \times 100=35\%\]",
                    r"\[3+32\%=35\%\]", r"\[7/0=35\%\]", r"\[35 kg=35\%\]",
                    r"\[35\% \approx 35\%\]", r"\[35\% or 0.35\]",
                    r"\[36\%\]" + "\n" + r"\[35\%\]",
                    "The percentage change is 35 percentage points.",
                    "The growth rate is 36%. We finish.", "I got 36.",
                    "Converting to a percentage, the annual growth rate is 36%.",
                    "Given 36% is correct.", "This is a draft.", "Approx. 35%.",
                    "For reference only.\n\\[\n35\\%\n\\]", "Under an assumption.\n" + r"\[35\%\]",
                    "The original rate is 36%.", "Final amount = 36.", r"\[\pi\]",
                ]:
                    for ref in (key, miss):
                        assert verifier.verify(ref, prior + final).equivalent is None, prior


def test_percent_history_preserves_declared_scale_and_tolerance():
    final = "\n" + r"Final answer: \boxed{35\%}"
    for bare, unit in [("35", "percent"), ("0.35", "ratio")]:
        prior = rf"\[{bare}\]"
        assert Verifier(completion=True).verify("35%", prior + final).equivalent is None
        exact = Verifier(completion=True, unit=unit)
        assert exact.verify(bare, prior + final).equivalent is True
        assert exact.verify(bare, r"The result is \boxed{35\%}").equivalent is True
        tol = Verifier(completion=True, unit=unit, abs_tol="0.01")
        end = r"Final answer: approximately \boxed{35.005\%}"
        assert tol.verify(bare, end).equivalent is True
        assert tol.verify(bare, r"\[35\%=35.005\%\]" + "\n" + end).equivalent is None
        assert exact.verify(bare, end).equivalent is None
    assert Verifier(completion=True, unit="ratio").verify(
        "0.35", r"The required ratio is \boxed{0.35}").equivalent is True


def test_percent_claims_share_limits_and_original_source_positions():
    final = r"Final answer: \boxed{35\%}"
    conversion = r"\[0.35=35\%\]" + "\n" + final
    assert Verifier(completion=True, tokens=6).verify("35%", conversion).equivalent is True
    assert Verifier(completion=True, tokens=5).verify(
        "35%", conversion).status == "resource_limit_exceeded"
    display = r"\[35\%\]" + "\n"
    verifier = Verifier(completion=True)
    assert verifier.verify("35%", display * 8 + final).equivalent is True
    assert verifier.verify("35%", display * 9 + final).equivalent is None
    assert verifier.verify("35%", r"\[" + "=".join(["35%"] * 9) + "\\]\n" + final).equivalent is None
    actual = "<think>π</think>\nWork π.\n" + r"\[35\% = 36\% = 35\%\]" + "\n" + final
    for key in ("35%", "36%"):
        result = verifier.prepare(key).verify(actual)
        assert (result.status, result.side, result.offset) == (
            "inconclusive", "actual", actual.encode().index(b"36"))


def test_a_matching_magnitude_cannot_change_what_the_rate_describes():
    verifier = Verifier(completion=True)
    for display in [r"\[35\%\]", "\\[\n35\\%\n\\]"]:
        prior = "The percentage increase is:\n" + display + "\n"
        assert verifier.verify("35%", prior + r"Final answer: \boxed{35\%}").equivalent is True
        assert verifier.verify(
            "35%", prior + r"The percentage increase is \boxed{35\%}").equivalent is True
        for title in ("The percentage decrease is", "The probability is"):
            assert verifier.verify("35%", prior + title + r" \boxed{35\%}").equivalent is None
    history = "The annual growth rate is 35%.\n"
    assert verifier.verify(
        "35%", history + r"The average monthly growth rate is \boxed{35\%}").equivalent is None
    assert verifier.verify(
        "35%", history + "The monthly growth rate is 35%.\n" + r"Final answer: \boxed{35\%}"
    ).equivalent is None


def test_pending_percent_subject_survives_intervening_work():
    grade = Verifier(completion=True)
    end = "\n" + r"\[35\%\]" + "\n" + r"The percentage increase is \boxed{35\%}"
    for heading in ("The probability is:", "The percentage decrease is:",
                    "**The probability is:**", "The percentage increase in the cost is:"):
        for work in ("We simplify.", "The calculation is:", "The percentage increase is:"):
            text = heading + "\n" + work + end
            for key in ("35%", "36%"):
                assert grade.verify(key, text).equivalent is None, text
    assert grade.verify("35%", "The percentage increase is:\nWe simplify." + end).equivalent is True


def test_percent_does_not_hide_earlier_claims_or_qualifiers():
    final = "\n" + r"\[35\%\]" + "\n" + r"Final answer: \boxed{35\%}"
    for mode in ("completion", "final_line"):
        for opts, key, miss in [({}, "35%", "36%"), ({"unit": "ratio"}, "0.35", "0.36"),
                                ({"unit": "percent"}, "35", "36")]:
            grade = Verifier(extraction=mode, **opts)
            for prior in [
                r"- \( t \) = number of months = 2" + "\nWe compute the change.",
                "Given a rate of 12%, we calculate the requested percentage.",
                "Use the given probability 12% to compute the requested percentage.",
                "<think>I guessed the percentage.</think>\nWe simplify.",
            ]:
                assert grade.verify(key, prior + final).equivalent is True, prior
                assert grade.verify(miss, prior + final).equivalent is False, prior
            for prior in [
                "The ratio is **0.36**.", r"The value is \(\mathbf{36}\).",
                "The required percentage is ３６.", "It should be ⅓.",
                "Given a rate of 36%, we compute the final value as thirty-six percent.",
                "I guessed the percentage.", "This was invalidated.\nWe simplify.",
                "This is a preliminary calculation.", "I think.", "I believe.",
                "We calculate the percentage.\n\\[\n" + r"\frac{7}{20}=\frac{36}{100}" + "\n\\]",
                "We simplify.\n\\[\n" + r"\frac{0}{0}=0" + "\n\\]",
            ]:
                for ref in (key, miss):
                    assert grade.verify(ref, prior + final).equivalent is None, prior
