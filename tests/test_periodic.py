"""Check periodic families against exact integer and rational-coordinate membership."""
from fractions import Fraction
from math import lcm
from random import Random

from verimath import Verifier


def notation(parts):
    return " ∪ ".join(f"{{({a}+({d})*k)/12 | k∈ℤ}}" for a, d in parts)


def members(parts, period):
    return {i for i in range(period) if any((i-a) % abs(d) == 0 for a, d in parts)}


def test_small_unions_against_independent_membership():
    rng = Random(2741)
    verifier = Verifier(answer_type="periodic")
    for trial in range(48):
        left = [(rng.randrange(-12, 13), rng.choice([-6, -1, 2, 3, 4, 6])) for _ in range(rng.randrange(1, 4))]
        a, d = left[0]
        if trial % 2:
            right = [(a, 2*d), (a+d, -2*d), *left[1:]]
        else:
            right = [(a+1, d), *left[1:]]
        period = lcm(*(abs(step) for _, step in left+right))
        equal = members(left, period) == members(right, period)
        assert verifier.verify(notation(left), notation(right)).equivalent is equal


def test_limits_and_prepared_comparison():
    grader = Verifier(answer_type="periodic")
    key = grader.prepare("{2k|k in Z} ∪ {19999k|k in Z}")
    assert key.verify("{2n|n in Z} ∪ {20001n|n in Z}").status == "resource_limit_exceeded"
    assert key.verify("{19999n|n in Z} ∪ {2n|n in Z}").equivalent is True
    repeated = " ∪ ".join(["{2k|k in Z}"]*33)
    assert grader.verify("2k,k in Z", repeated).status == "resource_limit_exceeded"
    assert grader.verify("k,k in Z", "k" + "("*36 + "k" + ")"*36 + ",k in Z").equivalent is None
    assert Verifier().verify("k,k in Z", "k,k in Z").equivalent is None


def test_restrictions_cannot_be_hidden_by_a_later_answer_heading():
    grader = Verifier(answer_type="periodic", completion=True)
    for prior in [
        "Only even n are permitted.",
        "Only one family is shown.",
        "Restrict the index n to even integers.",
        "The formula holds only for natural n.",
    ]:
        text = prior + "\nSimplify.\nFinal answer: " + r"\boxed{x=2n,n in Z}"
        assert grader.verify("x=2n,n in Z", text).equivalent is None
        assert grader.verify("x=4n,n in Z", text).equivalent is None
    full = r"<think>Only even n are permitted.</think>Thus \boxed{x=2n,n in Z}"
    assert grader.verify("x=2n,n in Z", full).equivalent is True
    assert grader.verify("x=4n,n in Z", full).equivalent is False


def test_boxed_index_restriction_diagnostic():
    grader = Verifier(answer_type="periodic", completion=True)
    text = "解答\nWith k odd, use " + r"\boxed{k,k\in\mathbb{Z}}."
    verdict = grader.verify("k,k in Z", text)
    assert (verdict.status, verdict.side, verdict.offset) == (
        "inconclusive", "actual", text.encode().index(b"\\boxed"))
    assert grader.verify("k,k in Z", r"\boxed{k} where k is any integer.").equivalent is True


def mixed_notation(families):
    # Each scalar value is represented by its rational and pi coefficients.
    # All integer binders and products are explicit in the submitted union.
    names = "knj"
    parts = []
    for i, ((a, b), (c, d)) in enumerate(families):
        name = names[i % len(names)]
        parts.append(f"{{({a})+({b})*π+(({c})+({d})*π)*{name} | {name}∈ℤ}}")
    return " ∪ ".join(parts)


def point_at(family, index):
    start, step = family
    return tuple(a + index*s for a, s in zip(start, step, strict=True))


def contains(family, point):
    # Direct coordinate membership; no line normalization or residue
    # enumeration from the engine is used as the oracle.
    start, step = family
    axis = 0 if step[0] else 1
    index = (point[axis] - start[axis]) / step[axis]
    return index.denominator == 1 and point_at(family, index) == point


def test_periodic_mixed_offsets_steps_and_directions():
    v = Verifier(answer_type="periodic")
    for left, right, expected in [
        ("{1+2*pi*k | k in Z}", "{1-2*pi*n | n in Z}", True),
        ("{1+2*pi*k | k in Z}", "{1+4*pi*n | n in Z}", False),
        ("{1+2*pi*k | k in Z}", "{2*pi*n | n in Z}", False),
        ("{1+2*pi*k | k in Z}", "{1+pi+2*pi*n | n in Z}", False),
        ("{1+2*pi+(3+4*pi)*k | k in Z}", "{-2-2*pi+(-3-4*pi)*n | n in Z}", True),
        ("{1+2*pi+(3+4*pi)*k | k in Z}", "{-2-pi+(-3-4*pi)*n | n in Z}", False),
        ("{1+2*pi+(2+4*pi)*k | k in Z}", "{2+4*pi+(2+4*pi)*n | n in Z}", False),
        ("{pi+k | k in Z}", "{2*pi+k | k in Z}", False),
        ("{(1+pi)*k | k in Z}", "{(1-pi)*n | n in Z}", False),
        ("{(22-7*pi)*k | k in Z}", "{(7*pi-22)*n | n in Z}", True),
        ("{1/2+(pi/3)*k | k in Z}", "{1/2+pi+(pi/3)*n | n in Z}", True),
        ("{k | k in Z} ∪ {pi*n | n in Z}",
         "{pi*j | j in Z} ∪ {2*m | m in Z} ∪ {2*m+1 | m in Z}", True),
        ("{k | k in Z} ∪ {pi*n | n in Z}", "{k | k in Z}", False),
        ("{1+(2+pi)*k | k in Z}", r"\emptyset", False),
    ]:
        assert v.verify(left, right).equivalent is expected, (left, right)
        assert v.verify(right, left).equivalent is expected, (left, right)
        assert v.prepare(left).compare(v.prepare(right)).equivalent is expected

    # Other lines meet the rational axis at 1 and 3. Those finite crossings
    # do not repair the infinitely many odd integers missing from the right.
    crossings = "{1+pi*k | k in Z} ∪ {3+pi*k | k in Z}"
    left = "{k | k in Z} ∪ " + crossings
    right = "{2*k | k in Z} ∪ " + crossings
    assert v.verify(left, right).equivalent is False
    assert v.verify(right, left).equivalent is False


def test_generated_mixed_progression_splits_against_coordinate_membership():
    rng = Random(20601)
    v = Verifier(answer_type="periodic", cache_size=0)
    for trial in range(36):
        a, b = (Fraction(rng.randint(-5, 5), rng.randint(1, 4)) for _ in range(2))
        c = Fraction(0) if trial % 3 == 0 else Fraction(rng.choice([-3, -1, 1, 3]), rng.randint(1, 4))
        d = Fraction(0) if trial % 3 == 1 else Fraction(rng.choice([-3, -1, 1, 3]), rng.randint(1, 4))
        family = ((a, b), (c, d))
        # This direction is nonparallel to the first, including both axis
        # cases and all sign combinations.
        crossing = ((Fraction(rng.randint(-3, 3)), Fraction(rng.randint(-3, 3))),
                    (-d, c))
        m = rng.randint(2, 4)
        split = []
        for residue in range(m):
            # Shift and reverse individual classes without changing their
            # residues in the original integer index.
            offset = point_at(family, residue + m*rng.randint(-2, 2))
            sign = rng.choice((-1, 1))
            split.append((offset, (sign*m*c, sign*m*d)))
        left = [family, crossing]
        right = [*split, crossing]
        rng.shuffle(right)
        key, actual = mixed_notation(left), mixed_notation(right)
        assert v.verify(key, actual).equivalent is True, (left, right)
        assert v.verify(actual, key).equivalent is True
        assert v.prepare(key).compare(v.prepare(actual)).equivalent is True

        removed = rng.choice(split)
        partial = [part for part in right if part != removed]
        # Distinct index classes on the original line are disjoint. A second
        # nonparallel line can meet the removed family in at most one point.
        witnesses = [point_at(removed, j) for j in range(-2, 3)]
        assert any(any(contains(part, p) for part in left)
                   and not any(contains(part, p) for part in partial)
                   for p in witnesses)
        incomplete = mixed_notation(partial)
        assert v.verify(key, incomplete).equivalent is False, (left, partial)
        assert v.verify(incomplete, key).equivalent is False


def test_periodic_mixed_binding_and_zero_step_stay_conservative():
    v = Verifier(answer_type="periodic")
    key = "x=1+(2+pi)*k,k in Z"
    for bad in (
        "x=1+(2+pi)*k",
        "x=1+(2+pi)*k,k in N",
        "x=1+(2+pi)*k,k in Z,k>0",
        "x=1+(2+pi)*k+m,k in Z",
        "x=1+(2+pi)*x,x in Z",
        "{1+pi+0*k | k in Z}",
        "{1+pi+(k-k) | k in Z}",
        "{1+(2+pi)*k^2 | k in Z}",
        "{1+pi^2*k | k in Z}",
        "{1+(2+pi)*k/(k-1) | k in Z}",
        "{k/pi | k in Z}",
        "{1+(2+pi)*k | k in Z} ∪ {1+pi*n}",
        "x=1+(2+pi)*k,k in Z,",
    ):
        assert v.verify(key, bad).equivalent is None, bad
    assert Verifier().verify(key, key).equivalent is None
    other_target = Verifier(answer_type="periodic", variable="t")
    assert other_target.verify("t=1+(2+pi)*k,k in Z",
                               "t=3+pi+(2+pi)*n,n in Z").equivalent is True
    assert other_target.verify("t=1+(2+pi)*k,k in Z",
                               "x=1+(2+pi)*n,n in Z").equivalent is None


def test_periodic_mixed_completions_and_diagnostics():
    v = Verifier(answer_type="periodic", completion=True)
    key = "x=1+(2+pi)*k,k in Z"
    last = r"Final answer: \boxed{x=3+\pi+(2+\pi)n,n\in\mathbb{Z}}"
    assert v.verify(key, last).equivalent is True
    assert v.prepare(key).verify(last).equivalent is True
    for prior in ("Only even n are permitted.", "Only one family is shown.",
                  "Restrict the index n to natural numbers."):
        text = prior + "\nSimplify.\n" + last
        assert v.verify(key, text).equivalent is None
    assert v.verify(key, r"\boxed{x=3+\pi+(2+\pi)n} where n is any integer.").equivalent is True
    text = "解答\nFinal answer: " + r"\boxed{x=1+\pi+0*n,n\in\mathbb{Z}}"
    result = v.verify(key, text)
    assert (result.equivalent, result.side, result.offset) == (
        None, "actual", text.encode().index(b"1+"))
    assert "nonzero period" in result.message


def test_periodic_limits_are_shared_across_mixed_lines():
    # Each line alone uses 2204 enumerated residues on the left (2202 on
    # the right). A second distinct line cannot restart the 4096 allowance.
    v = Verifier(answer_type="periodic", work=250_000)
    left = "{k | k in Z} ∪ {1101*k | k in Z}"
    right = "{2*k | k in Z} ∪ {2*k+1 | k in Z}"
    assert v.verify(left, right).equivalent is True
    left2 = left + " ∪ {pi+k | k in Z} ∪ {pi+1101*k | k in Z}"
    right2 = right + " ∪ {pi+2*k | k in Z} ∪ {pi+2*k+1 | k in Z}"
    result = v.verify(left2, right2)
    assert result.status == "resource_limit_exceeded" and result.side == "comparison"
    assert "4096-residue" in result.message
    assert v.verify(left2, left2).equivalent is True  # structural proof needs no residues

    many = " ∪ ".join(f"{{{i}*pi+k | k in Z}}" for i in range(33))
    result = Verifier(answer_type="periodic").verify("k,k in Z", many)
    assert result.status == "resource_limit_exceeded" and result.side == "actual"

    for options, text in (
        ({"bits": 8}, "{k/127+127*pi*k | k in Z}"),
        ({"bits": 8}, "{127+k+127*pi*k | k in Z}"),
        ({"degree": 1}, "{(1+pi)*k | k in Z}"),
    ):
        limited = Verifier(answer_type="periodic", **options)
        result = limited.verify("k,k in Z", text)
        assert result.status == "resource_limit_exceeded" and result.side == "actual", text
        assert limited.verify("k,k in Z", "n,n in Z").equivalent is True
