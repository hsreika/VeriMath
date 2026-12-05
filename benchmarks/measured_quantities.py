"""Check independently labelled physical quantities on the pinned development partition."""
from fractions import Fraction
import re

from development_delta import interleaved_scalar_timings, run_comparison, time_comparisons
from functions_milestone_review import scalar


# Independent SI conversion table. Untested spellings fail the audit.
UNITS = {
    "m": ("length", Fraction(1)), "meter": ("length", Fraction(1)),
    "cm": ("length", Fraction(1, 100)), "centimeter": ("length", Fraction(1, 100)),
    "km": ("length", Fraction(1000)), "kilometer": ("length", Fraction(1000)),
    "s": ("time", Fraction(1)), "second": ("time", Fraction(1)),
    "min": ("time", Fraction(60)), "minute": ("time", Fraction(60)),
    "h": ("time", Fraction(3600)), "hour": ("time", Fraction(3600)),
    "kg": ("mass", Fraction(1)), "kilogram": ("mass", Fraction(1)),
    "g": ("mass", Fraction(1, 1000)), "gram": ("mass", Fraction(1, 1000)),
}


def unit_scale(label):
    label = label.strip()
    rate = re.fullmatch(r"([a-z]+)(?:/| per )([a-z]+)", label)
    if rate:
        length, scale = unit_scale(rate[1])
        duration, period = unit_scale(rate[2])
        if (length, duration) != ("length", "time"):
            raise ValueError("unsupported compound dimension")
        return "speed", scale / period
    power = 1
    for text, n in (("square ", 2), ("cubic ", 3)):
        if label.startswith(text):
            label, power = label[len(text):], n
    suffix = re.search(r"\^([23])$|([²³])$", label)
    if suffix:
        if power != 1:
            raise ValueError("repeated power")
        power = int(suffix[1]) if suffix[1] else (2 if suffix[2] == "²" else 3)
        label = label[:suffix.start()]
    name = label if label in UNITS else label.removesuffix("s")
    if name not in UNITS:
        raise ValueError("unknown unit")
    dimension, scale = UNITS[name]
    if power > 1 and dimension != "length":
        raise ValueError("unexpected powered unit")
    return {2: "area", 3: "volume"}.get(power, dimension), scale**power


def measurement(text):
    text = re.sub(r"\\(?:[,;:]| )(?=\s*\\(?:text|mathrm)\{)", " ", text.strip())
    text = re.sub(r"\\(?:text|mathrm)\{\s*~?\s*([^{}]+?)\s*\}", r" \1", text)
    text = re.sub(r"\^\{([23])\}", r"^\1", text)
    value = re.fullmatch(r"(.+?)\s*((?:square |cubic )?[a-z]+(?:/| per )?[a-z]*(?:\^[23]|[²³])?)", text)
    if not value:
        raise ValueError("missing magnitude or unit")
    dimension, scale = unit_scale(value[2])
    magnitude = re.sub(r"(?:\\[,;:]|\\quad|\\ |~)\s*$", "", value[1].strip())
    return dimension, scalar(magnitude) * scale


def submitted(text):
    visible = text.rsplit("</think>", 1)[-1].strip()
    if visible.count(r"\boxed{") != 1:
        raise ValueError("expected one terminal boxed measurement")
    before, body = visible.split(r"\boxed{")
    depth = 1
    for index, ch in enumerate(body):
        depth += (ch == "{") - (ch == "}")
        if depth == 0:
            break
    else:
        raise ValueError("unterminated box")
    tail = body[index+1:].strip().removesuffix(".").strip()
    for open_, close in [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]:
        if before.rstrip().endswith(open_):
            if tail.startswith(close):
                tail = tail[len(close):].strip()
            elif tail.endswith(close):
                tail = tail[:-len(close)].strip()
            else:
                raise ValueError("missing closing delimiter")
            break
    for open_, close in [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")]:
        if tail.startswith(open_) and tail.endswith(close):
            tail = tail[len(open_):-len(close)].strip()
            break
    return measurement((body[:index]+" "+tail).strip())


def audit(entry):
    from verimath import Verifier
    expected = measurement(entry["expected"])
    observed = submitted(entry["actual"])
    if expected[0] != observed[0] or (expected[1]-observed[1]).equals(0) is not True or entry["after"] != "equivalent":
        raise ValueError("different physical quantities or missing exact certificate")
    base = {"length": "meters", "area": "square meters", "volume": "cubic meters",
            "speed": "meters per second", "time": "seconds", "mass": "kilograms"}[expected[0]]
    grader = Verifier(completion=True)
    visible = entry["actual"].rsplit("</think>", 1)[-1]
    if (grader.verify(f"{expected[1] + 1} {base}", entry["actual"]).equivalent is not None
            or grader.verify("1", entry["actual"]).equivalent is not None
            or grader.verify(entry["expected"], "Final answer: 123.\n"+visible).equivalent is not None):
        raise ValueError("magnitude, unit or conflicting-declaration control failed")


def timings(previous_python):
    cases = []
    for n in range(1, 9):
        for a, b in [(f"{n} meters", f"{100*n} centimeters"),
                     (f"{n} hours", f"{60*n} minutes"),
                     (f"{n} square meters", f"{10000*n} square centimeters"),
                     (f"{36*n} kilometers per hour", f"{10*n} meters per second")]:
            assert measurement(a) == measurement(b)
            cases.append((a, b, True))
    controls = [(f"(x+{i})^2", f"x^2+{2*i}x+{i*i+d}", d == 0) for i in range(1, 17) for d in (0, 1)]
    focused, unchanged = time_comparisons(previous_python, cases, controls)
    return dict(conversions=focused, scalar_controls=unchanged, distinct_pairs=len(cases), rounds=5,
                **interleaved_scalar_timings(previous_python, controls))


if __name__ == "__main__":
    run_comparison(__doc__, audit, timings)
