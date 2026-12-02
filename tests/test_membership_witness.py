"""Check each membership witness by substituting its exact value in the original sets."""

import itertools
import json
import subprocess
import sys
from fractions import Fraction

from hypothesis import given, settings
from hypothesis import strategies as st
from verimath import MembershipWitness, Verifier


@st.composite
def interval(draw):
    endpoint = st.one_of(st.none(), st.fractions(min_value=-10, max_value=10, max_denominator=9))
    lo, hi = draw(endpoint), draw(endpoint)
    if lo is not None and hi is not None and lo > hi:
        lo, hi = hi, lo
    return lo, hi, draw(st.booleans()) and lo is not None, draw(st.booleans()) and hi is not None


def render(parts):
    return "t in " + " ∪ ".join(
        ("[" if lc else "(")
        + str(lo if lo is not None else "-inf")
        + ","
        + str(hi if hi is not None else "inf")
        + ("]" if rc else ")")
        for lo, hi, lc, rc in parts
    )


def contains(parts, point):
    return any(
        (lo is None or lo < point or (lc and lo == point))
        and (hi is None or point < hi or (rc and point == hi))
        for lo, hi, lc, rc in parts
    )


@settings(max_examples=300, derandomize=True, deadline=None)
@given(st.lists(interval(), min_size=1, max_size=4), st.lists(interval(), min_size=1, max_size=4))
def test_union_witness_is_an_exact_distinguishing_assignment(a, b):
    endpoints = sorted({x for lo, hi, _, _ in a + b for x in (lo, hi) if x is not None})
    # Membership is constant on each open cell of the combined endpoint partition.
    probes = endpoints + ([endpoints[0] - 1, endpoints[-1] + 1] if endpoints else [Fraction(0)])
    probes += [(x + y) / 2 for x, y in itertools.pairwise(endpoints)]
    equal = all(contains(a, x) == contains(b, x) for x in probes)
    v = Verifier(variable="t")
    result, witness = v.prepare(render(a)).inspect(render(b))
    assert result.equivalent is equal
    if equal:
        assert witness is None
    else:
        assert isinstance(witness, MembershipWitness) and witness.variable == "t"
        point = Fraction(witness.value)
        assert (witness.in_expected, witness.in_actual) == (contains(a, point), contains(b, point))
        assert witness.in_expected != witness.in_actual


def test_endpoints_interiors_rays_and_budget():
    grade = Verifier(variable="t", completion=True)
    for key, candidate, value, lhs in [
        ("t<2", "t<=2", "2", False),
        ("abs(t)<=3/7", "abs(t)<3/7", "-3/7", True),
        ("t in (1/2,2/3)", "t!=t", "3/5", True),
        ("t>4", "t!=t", "5", True),
        ("t< -4", "t!=t", "-5", True),
        ("t=t", "t!=t", "0", True),
        ("t in (0,1) ∪ (2,3)", "t in (0,1) ∪ (2,3]", "3", False),
    ]:
        verdict, w = grade.inspect(key, f"Work.\nFinal answer: {candidate}")
        assert verdict.equivalent is False
        assert (w.variable, w.value, w.in_expected, w.in_actual) == ("t", value, lhs, not lhs)
    # No representable rational above 7 fits a 3-bit numerator and positive denominator.
    verdict, w = Verifier(bits=3).inspect("x>7", "x!=x")
    assert verdict.equivalent is False and w is None
    v = Verifier()
    for key, actual in [("x<2", "2>x"), ("x", "x+1"), ("1/0", "\ud800"), ("1", "\ud800"), ("1", "1/0")]:
        plain = v.verify(key, actual)
        result, w = v.inspect(key, actual)
        assert w is None
        assert (result.status, result.side, result.offset, result.witness) == (
            plain.status,
            plain.side,
            plain.offset,
            plain.witness,
        )


def test_cli_explains_direct_and_selected_row():
    cmd = [sys.executable, "-Im", "verimath", "explain"]
    result = subprocess.run([*cmd, "--variable", "t", "t<2", "t<=2"], capture_output=True, check=False)
    assert result.returncode == 1
    assert (
        result.stdout.decode().splitlines()[-1] == "  t = 2 belongs only to the submitted solution set"
    )
    row = {"id": "boundary", "expected": "t<2", "actual": "t<=2", "variable": "t"}
    line = subprocess.run(
        [*cmd, "--line", "2"],
        input=b"skipped\n" + json.dumps(row).encode(),
        capture_output=True,
        check=False,
    )
    assert line.returncode == 1 and line.stdout.splitlines()[1:] == result.stdout.splitlines()
