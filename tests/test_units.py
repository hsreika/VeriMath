"""Exercise units through wheel parsing, source diagnostics, batches and rewards."""

import json
import subprocess
import sys
from fractions import Fraction

import pytest
from verimath import VerificationError, Verifier, verify
from verimath.trl import make_reward


def test_missing_dimensional_label_does_not_rebind_its_exponent():
    # The layout-only span in the source key has lost its area unit.
    # Removing it would turn a reported area of 34 into 34 squared.
    damaged = r"34\mathrm{~}^{2}"
    assert verify(damaged, "34").equivalent is None
    assert verify("34", damaged).equivalent is None
    assert verify(damaged, "1156").equivalent is None
    assert verify("34 ^{2}", "1156").equivalent is True


def test_marked_angles_against_rational_turns():
    grader = Verifier(workers=1, cache_size=0)
    for turns in map(Fraction, ("-7/3", "-1", "-1/3600", "0", "1/16", "1/3", "1", "19/4")):
        degrees = 360 * turns
        radians = 2 * turns
        key = grader.prepare(rf"\frac{{{degrees.numerator}}}{{{degrees.denominator}}}^\circ")
        for extra_turn, expected in [(0, True), (2, False)]:
            q = radians + extra_turn
            text = rf"\frac{{{q.numerator}\pi}}{{{q.denominator}}} \mathrm{{rad}}"
            assert key.compare(grader.prepare(text)).equivalent is expected
        assert key.verify(str(degrees)).equivalent is None
    small = Verifier(tokens=2)
    assert small.verify("1°", "1°").equivalent is True
    assert small.verify("1°", "-1°").status == "resource_limit_exceeded"
    assert small.verify("1°", "2°").equivalent is False


def test_explicit_quantities_and_conversion_precision():
    duration = Verifier(unit="minutes")
    for candidate in (
        "45",
        "45 minutes",
        "2700 s",
        "3/4 h",
        r"45\ min",
        r"\frac{3}{4}\,\mathrm{h}",
        r"$\boxed{3/4}\,\text{hours}$",
        r"$\boxed{3/4}$ hours",
        "(1 - 1/4) h",
    ):
        assert duration.verify("45", candidate).equivalent is True, candidate
    assert duration.verify("45", "45 hours").equivalent is False
    assert duration.verify("45", "3/4").equivalent is False
    assert verify("45", "45 min").equivalent is None
    assert Verifier(unit="µm").verify("1 mm", "1000 μm").equivalent is True
    assert Verifier(unit="l").verify("1 litre", "1000mL").equivalent is True
    assert Verifier(unit="kg").verify("1", "1000000 mg").equivalent is True
    grade = Verifier(unit="min", abs_tol="0.01").prepare("1 h")
    assert grade.verify("3600.6 s").equivalent is True
    assert grade.verify("3600.60000000000000000001 s").equivalent is False
    assert grade.compare(Verifier(unit="minutes", abs_tol=".010").prepare("3600 s")).equivalent is True
    assert grade.compare(Verifier(unit="s", abs_tol=".01").prepare("3600 s")).equivalent is None
    assert Verifier(unit="ms", bits=8).verify("1", "1 s").status == "resource_limit_exceeded"
    assert Verifier(unit="min", tokens=1).verify("1", "1 min").status == "resource_limit_exceeded"


def test_unit_binding_and_original_offsets():
    g = Verifier(unit="min", completion=True)
    text = "数学\n" + r"Final answer: $\boxed{45}\,\mathrm{kg}$."
    v = g.verify("45", text)
    assert (v.equivalent, v.side, v.offset) == (False, "actual", text.encode().index(b"kg"))
    assert "kg" in v.explain(actual=text)
    with pytest.raises(VerificationError) as failure:
        g.prepare("45 kg")
    assert (
        failure.value.result.status == "unsupported_expression"
        and failure.value.result.side == "expected"
    )
    for invalid in [
        "45 kg/m",
        "45 unknown",
        "1h 30min",
        "1/2h",
        "45 min s",
        "45 CM",
        "1+2 min",
        "1/0 kg",
        "1 m + 44 m",
        r"\boxed{45 h} min",
        r"Do not submit $\boxed{45}$ min.",
        r"$2 \times \boxed{45} \text{min}$",
        r"\boxed{45} or \boxed{1} hours",
        r"\boxed{45}\text{oops} min",
    ]:
        assert g.verify("45", invalid).equivalent is None, invalid
    assert g.verify("45", "45 m²").equivalent is False
    assert g.verify("45", "45 m³").equivalent is False
    for ctor in (
        {"unit": "ounces"},
        {"unit": "KM"},
        {"unit": "m", "variable": "m"},
        {"unit": "cm", "choices": "AB"},
        {"unit": "g", "answer_type": "set"},
    ):
        with pytest.raises(ValueError):
            Verifier(**ctor)


def test_all_scale_pairs_against_rational_factors():
    # Independent factors in seconds, metres, grams and litres.
    for factors in (
        {"ms": Fraction(1, 1000), "s": 1, "min": 60, "h": 3600, "d": 86400},
        {"µm": Fraction(1, 10**6), "mm": Fraction(1, 1000), "cm": Fraction(1, 100), "dm": Fraction(1, 10), "m": 1, "km": 1000},
        {"μm²": Fraction(1, 10**12), "mm²": Fraction(1, 10**6), "cm²": Fraction(1, 10**4), "dm²": Fraction(1, 100), "m²": 1, "km²": 10**6},
        {"mg": Fraction(1, 1000), "g": 1, "kg": 1000},
        {"µm³": Fraction(1, 10**15), "mm³": Fraction(1, 10**6), "cm³": Fraction(1, 1000),
         "dm³": 1, "m³": 1000, "km³": 10**12, "mL": Fraction(1, 1000), "L": 1},
    ):
        for target, basis in factors.items():
            g = Verifier(unit=target)
            for name, scale in factors.items():
                for n in (Fraction(-7, 13), 0, 13):
                    key = str(Fraction(n) * scale / basis)
                    assert g.verify(key, f"{n} {name}").equivalent is True
                    assert g.verify(key, f"{n + 1} {name}").equivalent is False


def test_metric_area_spelling_dimensions_and_offsets():
    grade = Verifier(unit="square centimeters", completion=True, require_unit=True).prepare("1")
    for candidate in [
        "100 mm²", "100 square millimetres", r"100 \mathrm{mm}^{2}",
        r"100 \text{mm^2}", r"Thus \(\boxed{.0001}\) square meters.",
        r"Final answer: $\boxed{.0001}\,\text{ m}^2$",
    ]:
        assert grade.verify(candidate).equivalent is True, candidate
    assert grade.verify("1 mm²").equivalent is False
    assert grade.verify("1").equivalent is None
    actual = "答\n" + r"Final answer: $\boxed{1}\,\mathrm{cm}$"
    result = grade.verify(actual)
    assert (result.equivalent, result.side, result.offset) == (False, "actual", actual.encode().index(b"cm"))
    assert grade.verify("1 cm^3").equivalent is False
    for invalid in ["1 cm^4", "1 cm²/s", "1 cm²²", "1 square square meters", "1 square kg",
                    r"\boxed{1 cm²} m²", r"do not submit \boxed{1} square centimeters.",
                    r"\boxed{1} yuan per square meter.", "1/0 cm", "1+2 cm²"]:
        assert grade.verify(invalid).equivalent is None, invalid
    for label in ["s²", "square kg", "m^4", "cm²²"]:
        with pytest.raises(ValueError):
            Verifier(unit=label)
    assert Verifier(unit="cm²", abs_tol=".01").verify("1", "101 mm²").equivalent is True
    assert Verifier(unit="cm²", abs_tol=".01").verify("1", "101.00001 mm²").equivalent is False
    assert Verifier(unit="µm²", bits=16).verify("1", "1 km²").status == "resource_limit_exceeded"
    assert Verifier(variable="m").verify("m^2", "m*m").equivalent is True


def test_speed_scales_and_question_rubrics():
    # Independent factors in metres and seconds. Compare all ordered pairs.
    lengths = {"µm": Fraction(1, 10**6), "mm": Fraction(1, 1000), "cm": Fraction(1, 100),
               "dm": Fraction(1, 10), "m": 1, "km": 1000}
    times = {"ms": Fraction(1, 1000), "s": 1, "min": 60, "h": 3600, "d": 86400}
    speeds = {f"{length}/{period}": Fraction(metres) / seconds
              for length, metres in lengths.items() for period, seconds in times.items()}
    for target, scale in speeds.items():
        one = Verifier(unit=target, require_unit=True).prepare("1")
        for source, other in speeds.items():
            value = scale / other
            assert one.verify(f"{value} {source}").equivalent is True
            assert one.verify(f"{value + 1} {source}").equivalent is False

    speed = Verifier(unit="kilometres per hour", completion=True, require_unit=True)
    for text in ["10 m/s", "10 meters per second", "10m / s", r"$\boxed{10}\,\mathrm{m/s}$",
                 r"Thus \(\boxed{36}\) kilometers per hour.", r"\(10\) \(\text{m/s}\)"]:
        assert speed.verify("36", text).equivalent is True, text
    assert speed.verify("36", "36").equivalent is None
    for text in ["10 m/s²", "10 m/s/s", "10 kg/s", "10 m s", "10 mph", "10 m/s m/s",
                 r"Do not submit \boxed{36} km/h.", r"2 * \boxed{18} km/h"]:
        assert speed.verify("36", text).equivalent is None, text
    wrong = "解答\n" + r"Final answer: \(\boxed{36}\) meters."
    result = speed.verify("36", wrong)
    assert (result.equivalent, result.side, result.offset) == (False, "actual", wrong.encode().index(b"meters"))
    actual = Verifier(unit="s").verify("10", "10 meters per second")
    assert (actual.equivalent, actual.offset) == (False, 3)
    assert speed.verify("36 s", "36 km/h").status == "unsupported_expression"
    assert Verifier(unit="m/s", bits=8).verify("1", "1 km/ms").status == "resource_limit_exceeded"
    close = Verifier(unit="m/s", abs_tol="0.1").prepare("10")
    assert close.verify("36.36 km/h").equivalent is True
    assert close.verify("36.360001 km/h").equivalent is False
    assert verify("36", "36 km/h").equivalent is None


def test_cubic_units_in_model_answers():
    volume = Verifier(unit="litres", completion=True, require_unit=True).prepare("1")
    for answer in ["1 cubic decimetre", "1000 cm^3", "1000000 mm³",
                   r"Final answer: $\boxed{1000}\,\mathrm{cm}^{3}$",
                   r"Thus \(\boxed{.001}\) cubic meters.", r"1000 \text{cm^3}"]:
        assert volume.verify(answer).equivalent is True, answer
    actual = "答\n" + r"Final answer: $\boxed{1000}\,\mathrm{cm}^{2}$"
    result = volume.verify(actual)
    assert (result.equivalent, result.offset) == (False, actual.encode().index(b"cm"))
    for answer in ["1", r"\boxed{1 cm³} L", "1 cubic kg", "1 cm³/s", "1 cm³³",
                   "1 square cubic metres", r"Do not submit \boxed{1} cubic decimetre."]:
        assert volume.verify(answer).equivalent is None, answer
    assert Verifier(unit="L", abs_tol=".001").verify("1", "1001 cm³").equivalent is True
    assert Verifier(unit="L", abs_tol=".001").verify("1", "1001.01 cm³").equivalent is False
    assert Verifier(unit="µm³", bits=16).verify("1", "1 km³").status == "resource_limit_exceeded"
    assert Verifier(variable="m").verify("m^3", "m*m*m").equivalent is True


def test_volumes_with_pi_and_a_separately_wrapped_unit():
    for completion in (False, True):
        grade = Verifier(unit="mL", completion=completion, require_unit=True).prepare("2*pi")
        for answer in [r"\(\boxed{2\pi}\) \(\text{cm}^3\)", r"$2π$ $cm³$"]:
            assert grade.verify(answer).equivalent is True
        assert grade.verify(r"\[2π\] \[\mathrm{cm}^{3}\]").equivalent is True
        assert grade.verify("4π/2 cm³").equivalent is True
        assert grade.verify("2 * π cm³").equivalent is True
        assert grade.verify("−2π cm³").equivalent is False
        for text in ["2\nπ cm³", r"\(2π\) \(2 \text{cm}^3\)", r"\(2π\) \(cm³/s\)",
                     r"\(2π\) \(cm³ mL\)", r"\(2π\) \(cm³\]", r"$2π$ $$cm³$"]:
            assert grade.verify(text).equivalent is None, text


def test_angle_conversion_and_label_policy():
    angle = Verifier(unit="degrees", completion=True)
    for degrees in (Fraction(-45), Fraction(0), Fraction(1, 7), Fraction(90), Fraction(720)):
        radians = f"({degrees / 180}*pi) rad"
        for target in ("deg", "rad"):
            grade = Verifier(unit=target).prepare(f"{degrees} deg")
            assert grade.verify(radians).equivalent is True
            assert grade.verify(f"({degrees / 180 + 2}*pi) rad").equivalent is False
    for actual in ("90°", r"90^\circ", r"90^{\circ}", r"\boxed{90}\,\mathrm{degrees}",
                   r"Final answer: $\boxed{\frac{\pi}{2}}$ radians.", r"\boxed{90^\circ}"):
        assert angle.verify("90", actual).equivalent is True, actual
    assert Verifier(unit="rad").verify("1 rad", "(180/pi) deg").equivalent is True
    assert Verifier(unit="deg").verify("sqrt(2) deg", "(pi*sqrt(2)/180) rad").equivalent is True
    assert Verifier(unit="deg").verify("180", "3.14159 rad").equivalent is False
    assert Verifier(unit="deg", abs_tol="0.001").verify("180", "3.14159 rad").equivalent is True
    assert Verifier(unit="deg", abs_tol="1").verify("90", "(91*pi/180) rad").equivalent is True
    assert Verifier(unit="rad", require_unit=True).verify("pi", "pi").equivalent is None
    for malformed in ("90°C", "90°F", r"90\circ", r"90^\circ rad", "90° + 1°", "90 rad/s"):
        assert angle.verify("90", malformed).equivalent is None, malformed
    assert verify("90", "90°").equivalent is None
    text = "解答\n" + r"Final answer: $\boxed{45^{\circ}}$."
    wrong_dimension = Verifier(unit="min", completion=True).verify("45", text)
    assert (wrong_dimension.equivalent, wrong_dimension.side, wrong_dimension.offset) == (
        False, "actual", text.encode().index(b"^"))
    assert Verifier(unit="deg", degree=1).verify("1", "(1/pi) rad").status == "resource_limit_exceeded"


def test_batch_unit_metadata_and_training():
    records = [
        {"expected": "1", "actual": "60 s"},
        {"expected": "1", "actual": "60.6 s", "abs_tol": "0.01"},
        {"expected": "1", "actual": "1001 m", "unit": "km", "abs_tol": "0.001"},
        {"expected": "1", "actual": "1000 m", "unit": "km"},
        {"expected": "1", "actual": "1 kg"},
        {"expected": "1", "actual": "1", "unit": "km", "answer_type": "set"},
        {"expected": "1", "actual": "1 min", "answer_type": "auto"},
    ]
    data = b"\n".join(json.dumps(row).encode() for row in records)
    cmd = [sys.executable, "-Im", "verimath"]
    batch = subprocess.run(
        [*cmd, "batch", "--unit", "min"], input=data, check=False, capture_output=True
    )
    rows = [json.loads(line) for line in batch.stdout.splitlines()]
    assert batch.returncode == 2
    assert [row.get("result", {}).get("status") for row in rows] == [
        "equivalent",
        "equivalent",
        "equivalent",
        "equivalent",
        "not_equivalent",
        None,
        "unsupported_expression",
    ]
    assert rows[5]["error"]["code"] == "invalid_record"
    one = subprocess.run(
        [*cmd, "explain", "--unit", "min", "--line", "2"], input=data, check=False, capture_output=True
    )
    assert one.returncode == 0 and b"within absolute tolerance" in one.stdout
    reward = make_reward(unit="min", extraction="final_line")
    assert reward(
        ["Final answer: 0.75 h", "Final answer: 45 kg", "Final answer: 45 unknown"], ["45"] * 3
    ) == [1.0, 0.0, None]


def test_require_submitted_unit_across_entry_points():
    duration = Verifier(unit="min", require_unit=True, completion=True)
    prepared = duration.prepare("45")
    unlabeled = "<think>数</think>\nFinal answer: 45"
    for result in [duration.verify("45", unlabeled), prepared.verify(unlabeled)]:
        assert (result.status, result.side, result.offset) == (
            "inconclusive",
            "actual",
            len(unlabeled.encode()),
        )
    assert prepared.compare(duration.prepare("45")).equivalent is None
    assert prepared.compare(duration.prepare("3/4 h")).equivalent is True
    assert prepared.verify("0.75 h").equivalent is True
    assert prepared.verify("45 kg").equivalent is False
    assert duration.verify("45", "In hours this gives 0.75.\n" + r"\boxed{3/4}").equivalent is None
    assert duration.verify("45", "In hours this gives 0.75.\n" + r"\boxed{3/4 h}").equivalent is True
    with pytest.raises(ValueError, match="declared unit"):
        Verifier(require_unit=True)
    cmd = [sys.executable, "-Im", "verimath"]
    assert (
        subprocess.run(
            [*cmd, "explain", "--require-unit", "45", "45"], check=False, capture_output=True
        ).returncode
        == 2
    )
    rows = [{"expected": "45", "actual": "45", **row} for row in ({}, {"require_unit": False})]
    proc = subprocess.run(
        [*cmd, "batch", "--unit", "min", "--require-unit"],
        input=b"\n".join(json.dumps(row).encode() for row in rows),
        check=False,
        capture_output=True,
    )
    assert [json.loads(line)["result"]["status"] for line in proc.stdout.splitlines()] == [
        "inconclusive",
        "equivalent",
    ]
    assert make_reward(unit="min", require_unit=True)(["3/4 h", "45 kg", "45"], ["45"] * 3) == [
        1.0,
        0.0,
        None,
    ]


def test_auto_physical_conversions_match_rational_si_scales():
    grade = Verifier(cache_size=0)
    conversions = [
        ("meters", "centimeters", Fraction(100)), ("hours", "minutes", Fraction(60)),
        ("grams", "kilograms", Fraction(1, 1000)),
        ("square meters", "square centimeters", Fraction(10_000)),
        ("cubic centimeters", "cubic meters", Fraction(1, 1_000_000)),
        ("kilometers per hour", "meters per second", Fraction(5, 18)),
    ]
    for left, right, scale in conversions:
        for q in map(Fraction, ["0", "-7/3", "1/32", "125/2"]):
            expected = grade.prepare(f"{q} {left}")
            exact = f"{q*scale} {right}"
            assert expected.verify(exact).equivalent is True
            assert expected.compare(grade.prepare(exact)).equivalent is True
            assert expected.verify(f"{q*scale+1} {right}").equivalent is None
            assert expected.verify(str(q)).equivalent is None
    tiny = Verifier(tokens=2)
    assert tiny.verify("1 meter", "1 meter").equivalent is True
    assert tiny.verify("1 meter", "(1) meter").status == "resource_limit_exceeded"
    blocked = Verifier(bits=8).verify("1 meter", "999999999 kilometers")
    assert (blocked.status, blocked.side, blocked.offset) == ("resource_limit_exceeded", "actual", 0)


def test_auto_units_do_not_turn_algebra_into_physical_measurements():
    grade = Verifier()
    for term in ("6m", "6 m", "6 s", "6 cm", "6 min", "6 µm", "6 m/s", "6 square m"):
        assert grade.verify(term, term).equivalent is None
    assert Verifier(variable="m").verify("6m", "3m+3m").equivalent is True
    assert Verifier(unit="m").verify("6m", "8m").equivalent is False


@pytest.mark.parametrize("heading", [
    "The distance between A and B is",
    r"Thus, the distance between points \( B \) and \( A \) is",
    "The distance from location $P$ to location $Q$ is:",
    r"The distance from point \(A\) to point \(B\) is",
])
def test_endpoint_distance_has_its_own_nonnegative_length(heading):
    auto = Verifier(completion=True, cache_size=0)
    text = "<think>π. The distance between A and B is 4 meters.</think>\n" + heading
    marked = text + r" \(\boxed{300\,\text{cm}}\)."
    assert auto.verify("3 meters", marked).equivalent is True
    assert auto.verify("299 centimeters", marked).equivalent is None
    assert auto.verify("3", marked).equivalent is None
    assert auto.verify("3 seconds", text + r" \boxed{3 seconds}").equivalent is None
    for amount, verdict in [
        ("0", True), ("(sqrt(2)-1)", True), ("(1-sqrt(2))", None), ("(1-4)", None)
    ]:
        submission = text + "\n" + rf"\boxed{{{amount} meters}}."
        assert auto.verify(f"{amount} meters", submission).equivalent is verdict
        numeric = Verifier(completion=True, unit="m")
        assert numeric.verify(amount, text + rf" \boxed{{{amount}}}.").equivalent is verdict
    assert auto.verify("-3 meters", r"The depth is \boxed{-3 meters}.").equivalent is True


@pytest.mark.parametrize("subject", [
    "between A and A", r"from A to \(A\)", "between A and BC", "from A to B to C",
    "between point A and location B", "between A and B if X", "between A and B and C",
    "between A\u2028and B", r"from \(A$ to $B$", "between Α and B", "from A_1 to B",
])
def test_endpoint_names_require_one_distinct_explicit_pair(subject):
    answer = "The distance " + subject + r" is \boxed{3 meters}."
    assert Verifier(completion=True).verify("3 meters", answer).equivalent is None


@pytest.mark.parametrize("mode", ["completion", "final_line"])
def test_prior_distance_cannot_disappear_behind_a_generic_answer(mode):
    for prior in [
        "The distance between A and B is 4 meters.",
        "The distance from A to B has value 4 meters.",
        r"We checked. The distance from point $A$ to point $B$ is 3 meters.",
        r"**The distance between the points \(A\) and \(C\) is** 1 meter.",
        "The distance from B to A is:\n" + r"\[4 \text{m}\]",
    ]:
        prefix = "<think>π</think>\n" + prior + "\n"
        for opts, value in [({}, "3 meters"), ({"unit": "m"}, "3 m"), ({"unit": "m"}, "3")]:
            answer = prefix + rf"Final answer: \boxed{{{value}}}"
            result = Verifier(extraction=mode, **opts).verify("3 meters", answer)
            assert (result.equivalent, result.side, result.offset) == (
                None, "actual", answer.encode().rindex(b"3")
            )


def test_distance_heading_never_licenses_an_unresolved_branch():
    grade = Verifier(completion=True).prepare("3 meters")
    answer = r"The distance between A and B is \boxed{3 meters}."
    for prefix in ["Alternative scenario:\nWe simplify.", "Case 1.", "Use an approximate value."]:
        assert grade.verify(prefix + "\n" + answer).equivalent is None
    tiny = Verifier(completion=True, tokens=2)
    assert tiny.verify("3 meters", answer).equivalent is True
    assert tiny.verify("3 meters", answer.replace("3", "(3)")).status == "resource_limit_exceeded"


def test_distance_definitions_preserve_the_rubric():
    named = "The distance between A and B is "
    auto = Verifier(completion=True)
    numeric = Verifier(completion=True, unit="m")
    for verb in ["represented by d.", r"denoted by \(s\).", "computed by a formula."]:
        text = named + verb + "\n" + r"Final answer: \boxed{3 meters}"
        assert auto.verify("3 meters", text).equivalent is True
        assert numeric.verify("3", text).equivalent is True
    for claim in ["represented by d = 4 meters.", "represented by d.\nd = 4 meters.", "computed by a formula as 4.", "4 meters."]:
        text = named + claim + "\n" + r"Final answer: \boxed{3 meters}"
        assert auto.verify("3 meters", text).equivalent is None
    assert numeric.verify("3", named + r"\boxed{3 kg}").equivalent is False
    assert numeric.verify("3", named.rstrip() + ":\nFinal answer: 3 m").equivalent is True
    gsm = Verifier(unit="m", extraction="gsm8k")
    assert gsm.verify("3", named + "3 meters.\n#### 3").equivalent is True


@pytest.mark.parametrize(("unit", "value", "expression"), [
    ("min", 90, "1 h + 30 min"),
    ("km/h", 6, "1 km / 10 min"),
    ("m²", Fraction(3, 5), "2 m * 30 cm"),
    ("L", 24, "2 dm × 3 dm × 4 dm"),
    ("m", 500, "(1 km / 10 min) * 5 min"),
    ("s", Fraction(1, 2), "1 m / (2 m/s)"),
    ("mL", 1500, r"1\,\mathrm{L} + 500 \text{cm}^{3}"),
    ("cm", 10, "1 liter / 100 square centimeters"),
    ("m/s", 15, "(1 km - 100 m) / (30 s + .5 min)"),
    ("kg", 6, "(200 cm / 1 m) * 3000 g"),
    ("g", -250, r"-(\frac{1}{2} kg − 250 g)"),
    ("m", Fraction(3, 2), r"3/4 m/s \times 2 s"),
    ("m", Fraction(6, 5), r"1\quad m + 20\mathrm{cm}"),
    ("m", 4, "(2 m * 3 kg) / 1.5 kg"),
    ("µm³", 10**27, "1 km * 1 km * 1 km"),
])
def test_exact_dimensioned_arithmetic(unit, value, expression):
    grade = Verifier(unit=unit, require_unit=True, cache_size=0)
    expected = grade.prepare(str(value))
    assert expected.verify(expression).equivalent is True
    assert expected.compare(grade.prepare(expression)).equivalent is True
    assert grade.verify(expression, f"{value} {unit}").equivalent is True
    assert grade.verify(str(value + Fraction(1, 1009)), expression).equivalent is False


def test_exact_quantity_arithmetic_across_scales():
    # Check cross-unit operations against independent rational conversions.
    lengths = {"μm": Fraction(1, 10**6), "cm": Fraction(1, 100), "m": 1, "km": 1000}
    duration = {"ms": Fraction(1, 1000), "s": 1, "min": 60, "h": 3600, "d": 86400}
    for name, metres in lengths.items():
        for time, seconds in duration.items():
            reference = Fraction(7, 3) * metres / seconds
            text = f"7 {name} / 3 {time}"
            speed = Verifier(unit="m/s")
            assert speed.verify(str(reference), text).equivalent is True
            assert speed.verify(str(reference + 1), text).equivalent is False
            recovered = f"({text}) * 3 {time}"
            assert Verifier(unit="m").verify(str(7 * metres), recovered).equivalent is True


def test_quantities_retain_unit_and_extraction_boundaries():
    text = "1 m + 20 cm"
    assert Verifier().verify(text, text).equivalent is None
    assert Verifier(unit="m", answer_type="mixed_number").verify("1.2", text).equivalent is None
    grade = Verifier(unit="m", completion=True, abs_tol="0.01", require_unit=True)
    box = r"\boxed{1 m + 20 cm}"
    for prefix in ["", "Final answer: ", "<think>π</think>\nFinal answer: "]:
        assert grade.verify("1.19", prefix + box).equivalent is True
        assert grade.verify("1.189999", prefix + box).equivalent is False
    for bad in [
        r"\boxed{1 m + 20} cm", r"\boxed{1 m} + 20 cm", r"\boxed{1 m + 20 cm} m",
        r"\(1 m + 20\) cm", "Do not submit " + box, "If allowed, " + box,
        "The length is 3 m.\nFinal answer: " + box, box + " or " + box, box + " if requested",
    ]:
        assert grade.verify("1.2", bad).equivalent is None, bad
    final = Verifier(unit="m", extraction="final_line")
    assert final.verify("1.2", "Final answer: " + box).equivalent is True


def test_ambiguous_incompatible_and_undefined_quantities_need_review():
    for unit, answer in [
        ("m", "0 m + 0 kg"), ("m²", "1 m + 2 m²"), ("m", "1 m + 2"),
        ("min", "1 m + 44 m"), ("m", "1 m + 2 kg - 2 kg"),
        ("m", "1 m / (1 s - 1000 ms)"), ("m", "0 m * (1 m / 0 m)"),
        ("m", "1 m / 2 s * 3 s"), ("s", "1 m / 2 m/s"), ("s", "1 m / 2 m / s"),
        ("m", "1m+20cm"), ("m", "3 m-1 m"), ("m", "1 m ± 2 m"),
        ("m", "1 m + 2 cm^4"), ("m", "1 m + 2 mm²²"), ("m", "1 m + 2 rad"),
        ("m", "1 m + 20%"), ("m", r"1\quadmeters + 2 m"), ("m", r"1\quadm + 2 m"),
        ("m", "1 m\n-2 m"), ("m", "1 m\u2028+2 m"), ("m", "1 \\text{m\n} + 2 m"),
        ("m", "(1 m + 2 m) kg"), ("m", "1 m + 2 cm or 3 m"), ("m", "1 m + 2 cm = 1.02 m"),
    ]:
        assert Verifier(unit=unit).verify("3", answer).equivalent is None, answer
    # A single unambiguous wrong unit still establishes a difference.
    assert Verifier(unit="m").verify("3", "3 kg").equivalent is False


def test_quantity_expressions_share_limits_and_source_offsets():
    assert Verifier(unit="m", tokens=5, depth=0).verify("3", "1 m + 2 m").equivalent is True
    assert Verifier(unit="m").verify("64", " + ".join(["1 m"] * 64)).equivalent is True
    for limits, text in [
        ({"tokens": 4}, "1 m + 2 m"), ({"depth": 1}, "((1 m + 2 m))"),
        ({"bits": 4}, "8 km + 8 cm"), ({"work": 16}, "1 m + 20 cm"),
        ({}, " + ".join(["1 m"] * 65)),
        ({}, "(1 m³ * 1 m³ * 1 m³) / (1 m³ * 1 m³ * 1 m²)"),
    ]:
        result = Verifier(unit="m", **limits).verify("1", text)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual"), text
    for text, bad in [
        ("1 μm + 2 unknown", "unknown"), ("1 μm + 2 kg", "+"), ("1 μm / (1 s - 1000 ms)", "/")
    ]:
        answer = "<think>π</think>\n" + rf"Final answer: \boxed{{{text}}}"
        result = Verifier(unit="m", completion=True).verify("1", answer)
        assert (result.equivalent, result.side, result.offset) == (
            None, "actual", answer.encode().rindex(bad.encode())
        )


def test_repeated_sector_magnitudes_do_not_fill_two_dimensional_fields():
    # The arc length and area of a radius-2 sector spanning 2 radians are
    # both numerically 4. A single scalar key cannot grade these fields.
    grader = Verifier(completion=True)
    for length_unit, area_unit in (("cm", "cm²"), ("cm²", "cm")):
        answer = rf"The arc length is \(\boxed{4}\) {length_unit}, and the area is \(\boxed{4}\) {area_unit}."
        assert grader.verify("4", answer).equivalent is None

@pytest.mark.parametrize("heading,base,small,scale", [
    (r"The length of \(AB\) is", "meters", "centimeters", 100),
    (r"Thus, the length of \(\overline{CD}\) is", "meters", "centimeters", 100),
    ("The length of the arc of the sector is", "meters", "centimeters", 100),
    ("The length of the side of the square is", "meters", "centimeters", 100),
    ("The edge length of the cube is", "meters", "centimeters", 100),
    ("The slant height of the frustum is", "meters", "centimeters", 100),
    ("The height of the tower is", "meters", "centimeters", 100),
    ("The radius of the ball is", "meters", "centimeters", 100),
    ("The lateral surface area of the cone is", "square meters", "square centimeters", 10000),
    (r"The area of the right triangle \(ABC\) is", "square meters", "square centimeters", 10000),
    ("The volume of the frustum is", "cubic meters", "cubic centimeters", 1000000),
    ("The capacity of the bucket is", "cubic meters", "cubic centimeters", 1000000),
])
def test_new_physical_heading_requires_complete_magnitude_and_explicit_dimension(heading, base, small, scale):
    v = Verifier(completion=True, cache_size=0)
    for amount in (Fraction(0), Fraction(3, 2), Fraction(5, 3)):
        reference = v.prepare(f"{amount} {base}")
        exact = amount * scale
        actual = heading + rf" \boxed{{{exact} {small}}}."
        assert reference.verify(actual).equivalent is True, actual
        assert reference.verify(heading + rf" \boxed{{{exact}}} {small}.").equivalent is True
        assert reference.verify(heading + rf" \boxed{{{exact + 1} {small}}}.").equivalent is None
        assert reference.verify(heading + rf" \boxed{{{exact}}}.").equivalent is None
        assert v.verify(str(amount), actual).equivalent is None
        assert reference.verify(heading + rf" \boxed{{{exact} seconds}}.").equivalent is None
    assert v.verify(f"-3 {base}", heading + rf" \boxed{{-3 {base}}}.").equivalent is None
    assert v.verify(f"3 {base}", heading + rf" approximately \boxed{{3 {base}}}.").equivalent is None
    tiny = Verifier(completion=True, tokens=2)
    assert tiny.verify(f"3 {base}", heading + rf" \boxed{{3 {base}}}.").equivalent is True
    assert tiny.verify(f"3 {base}", heading + rf" \boxed{{(3) {base}}}.").status == "resource_limit_exceeded"


@pytest.mark.parametrize("heading", [
    r"The length of \(AB\) is", "The height of the tower is",
])
def test_new_physical_heading_does_not_license_qualified_or_partial_work(heading):
    v = Verifier(completion=True)
    text = heading + r" \boxed{3 meters}."
    for prior in ["For example:", "Case 1.", "Part II:", "Problem 3.", "Only if this is true:",
                  "Alternative scenario:", "I retract this.", "What follows is false.", "As a joke.",
                  "No.", "Do not submit this.", "Use an approximate value.", "The result was rounded."]:
        assert v.verify("3 meters", prior + "\n" + r"\[u=2\]" + "\n" + text).equivalent is None
    for prefix in [r"\[x=\]", r"\[\text{perhaps}\]", r"\[x+\]", r"\[x=2\] unrelated text"]:
        assert v.verify("3 meters", prefix + "\n" + text).equivalent is None
    assert v.verify("3 meters", r"\[x=2\]" + "\n" + text).equivalent is None
    assert v.verify("3 meters", r"\[1+2=3\]" + "\n" + text).equivalent is True


@pytest.mark.parametrize("prior", [
    r"The length of \(AB\) is 4 meters.",
    r"Work complete. The length of \(BA\) was 4 meters.",
    r"Work complete. **The length of \(AB\) equals** 4 meters.",
    r"We checked. **The length of \(AB\)** is 4 meters.",
    r"The length of \(AB\) is:" + "\n" + r"\[4 \text{m}\]",
    r"\[AB=4\]", r"\[BA=4\]", r"\[4=AB\]", r"\[4=BA\]",
    r"\(AB\) equals 4 meters.", r"\[\overline{BA}=4\]",
    r"\[A B=4\]", r"\[4= B A\]", r"- AB = 4 meters.",
])
def test_new_named_segment_cannot_replace_an_earlier_independent_measurement(prior):
    v = Verifier(completion=True)
    answer = prior + "\nWe checked the work.\n" + r"The length of \(AB\) is \boxed{3 meters}."
    result = v.verify("3 meters", answer)
    assert (result.equivalent, result.side) == (None, "actual"), prior


def test_new_named_segment_requires_unambiguous_prior_work():
    v = Verifier(completion=True)
    end = r"The length of \(AB\) is \boxed{3 meters}."
    for prior in [r"\[AC+AB=5\]", r"\[5=AB+AC\]", r"\[AB^2=9\]", r"\[2BA=4\]", r"\[A\,B=5\]"]:
        assert v.verify("3 meters", prior + "\nWe completed the calculation.\n" + end).equivalent is None, prior
    assert v.verify("3 meters", r"\[XY=2\]" + "\n" + end).equivalent is None
    assert v.verify("3 meters", r"\[x=3\]" + "\n" + end).equivalent is None
    assert v.verify("3 meters", r"\[3*2/2=3\]" + "\n" + end).equivalent is True


@pytest.mark.parametrize("prior", [
    "The height of the tower is 4 meters.",
    "Work complete. The height of the tower equals 4 meters.",
    "We checked. **The height of the tower was** 4 meters.",
    "We checked. **The height of the tower** is 4 meters.",
    "We measured. The height was 4 meters.",
    "Height of the tower: 4 meters.",
    "We measured. Height of tower = 4 meters.",
    "The height of the tower is:\n" + r"\[4 \text{m}\]",
])
def test_new_named_height_detects_competing_sentence_and_markdown_results(prior):
    text = prior + "\nWe checked the work.\n" + r"The height of the tower is \boxed{3 meters}."
    assert Verifier(completion=True).verify("3 meters", text).equivalent is None


@pytest.mark.parametrize("name", [
    r"The length of \(A\) is", r"The length of \(AA\) is", r"The length of \(ABC\) is",
    r"The length of \(AB+CD\) is", r"The length of \(AB_1\) is",
    "The length of the side of the triangle is", "The length of the arc of the circle is",
    "The length of the unrelated item is", "The height of the tower and the length of the wall are",
    "The height of the tower when x is 2 is", "The height of the tower or building is",
    "The height of the tower is approximately", "The slant height of the cube is",
])
def test_new_measurement_grammar_never_invents_an_object_quantity_or_scope(name):
    answer = name + r" \boxed{3 meters}."
    assert Verifier(completion=True).verify("3 meters", answer).equivalent is None


def test_new_velocity_is_signed_but_speed_is_a_magnitude():
    v = Verifier(completion=True)
    for heading in ["The velocity of the diver is", "The instantaneous velocity of the car is"]:
        assert v.verify("-3 meters per second", heading + r" \boxed{-3 meters per second}.").equivalent is True
        assert v.verify("3 meters per second", heading + r" \boxed{-3 meters per second}.").equivalent is None
        assert v.verify("-3 meters", heading + r" \boxed{-3 meters}.").equivalent is None
    assert v.verify("-3 meters per second", r"The speed of the cyclist is \boxed{-3 meters per second}.").equivalent is None
    assert v.verify("-3 meters", r"The depth is \boxed{-3 meters}.").equivalent is True


def test_calculation_for_a_physical_subject_checks_role_and_written_units():
    grade = Verifier(completion=True)
    answer = r"The height of the tower is \boxed{5 meters}."
    key = grade.prepare("500 centimeters")
    work = r"\[\text{Height}=2+3=5\,\text{m}\]"
    labelled = r"\[\text{Height}=5\,\text{m}\]" + "\n" + answer
    assert Verifier(completion=True, tokens=6).verify("5 meters", labelled).status == "resource_limit_exceeded"
    assert Verifier(completion=True, tokens=7).verify("5 meters", labelled).equivalent is True
    assert key.verify(work + "\n" + answer).equivalent is True
    for other in [
        work.replace("Height", "Length"), work.replace("{m}", "{cm}"),
        work.replace("2+3", "2+4"), r"\[h=5\]",
        "The tower height is 3 meters.\n" + work,
        "To find the height of the wall, compute.\n" + work,
        r"\[4\,\text{m}\]" + "\n" + work,
        "I retract this.\n" + work, "Case 1.\n" + work,
    ]:
        assert key.verify(other + "\n" + answer).equivalent is None, other
