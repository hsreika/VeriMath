"""Exact grading under question-declared percent and ratio scales."""
from fractions import Fraction
import json
import subprocess
import sys

from verimath import Verifier, verify
from verimath.trl import make_reward_from_columns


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
