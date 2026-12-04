"""Check real solution sets for absolute-value and quadratic predicates independently."""
from fractions import Fraction
from itertools import pairwise
import operator

from hypothesis import given, settings, strategies as st
from verimath import Verifier, verify

OPS = {"<": operator.lt, "<=": operator.le, "=": operator.eq, "!=": operator.ne,
       ">=": operator.ge, ">": operator.gt}
term = st.tuples(st.integers(-3, 3), st.integers(-5, 5), st.booleans())


@st.composite
def chains(draw):
    terms = draw(st.lists(term, min_size=2, max_size=5))
    ops = draw(st.lists(st.sampled_from(list(OPS)), min_size=len(terms)-1, max_size=len(terms)-1))
    return terms, ops


def source(chain):
    terms, ops = chain
    fragments = [f"|{a}*x+{b}|" if magnitude else f"({a}*x+{b})" for a,b,magnitude in terms]
    return fragments[0] + "".join(op+t for op,t in zip(ops, fragments[1:], strict=True))


def holds(chain, x):
    terms, ops = chain
    values = [abs(a*x+b) if magnitude else a*x+b for a,b,magnitude in terms]
    return all(OPS[op](a,b) for op,(a,b) in zip(ops, pairwise(values), strict=True))


def interior(lo, hi):
    if lo is None:
        return Fraction(0) if hi is None else hi-1
    return lo+1 if hi is None else (lo+hi)/2


def branch(term, x):
    a,b,magnitude = term
    return (-a,-b) if magnitude and a*x+b < 0 else (a,b)


def critical_points(chain):
    cuts = set()
    for left,right in pairwise(chain[0]):
        kinks = sorted({Fraction(-b,a) for a,b,magnitude in (left,right) if magnitude and a})
        cuts.update(kinks)
        for lo,hi in pairwise([None, *kinks, None]):
            x = interior(lo, hi)
            a,b = branch(left, x)
            c,d = branch(right, x)
            if a != c:
                crossing = Fraction(d-b, a-c)
                if (lo is None or lo < crossing) and (hi is None or crossing < hi):
                    cuts.add(crossing)
    return cuts


@settings(derandomize=True, max_examples=600, deadline=None)
@given(chains(), chains())
def test_against_exact_cell_decomposition(left, right):
    cuts = sorted(critical_points(left) | critical_points(right))
    probes = set(cuts)
    probes.update(interior(lo,hi) for lo,hi in pairwise([None, *cuts, None]))
    # Membership is constant between consecutive kinks and branch intersections.
    equivalent = all(holds(left,x) == holds(right,x) for x in probes)
    assert verify(source(left), source(right)).equivalent is equivalent


@settings(derandomize=True, max_examples=200, deadline=None)
@given(chains(), st.integers(1, 9))
def test_scale_and_reverse(chain, scale):
    terms, ops = chain
    inverse = {"<": ">", "<=": ">=", "=": "=", "!=": "!=", ">=": "<=", ">": "<"}
    scaled = [(a*scale,b*scale,magnitude) for a,b,magnitude in reversed(terms)]
    reversed_chain = scaled, [inverse[op] for op in reversed(ops)]
    assert verify(source(chain), source(reversed_chain)).equivalent is True


def test_quadratic_chains_and_limits():
    v = Verifier(variable="t", answer_type="interval")
    for key, answer in [
        ("0<t^2<4", "(-2,0) ∪ (0,2)"),
        ("-t^2-1<0", "t=t"),
        ("(t-3)^2<0", "t!=t"),
        ("(t-3)^2!=0", "t!=3"),
        ("t^3+t^2<=t^3+1", "[-1,1]"),
        ("1/9*t^2-1/16>=0", "(-inf,-3/4] ∪ [3/4,inf)"),
    ]:
        assert v.verify(key, answer).equivalent is True, (key, answer)
    for actual, mark in [("t^2<=2", "<="), ("t^3=0", "="), ("1/t=t", "/"), ("t^2<= ", "")]:
        result = v.verify("t=0", actual)
        assert result.equivalent is None and result.side == "actual"
        if mark:
            assert result.offset == actual.index(mark)
    for cap in [dict(bits=7), dict(work=65)]:
        result = Verifier(**cap).verify("x=0", "x^2+63x=0")
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual")


@settings(derandomize=True, max_examples=32, deadline=None)
@given(st.fractions(-8, 8, max_denominator=6), st.fractions(-8, 8, max_denominator=6),
       st.sampled_from([-3, -1, 1, 2]), st.sampled_from(list(OPS)))
def test_quadratic_solution_sets_and_witnesses(r, s, a, op):
    import sympy as sp
    from sympy.solvers.inequalities import solve_poly_inequality

    t = sp.Symbol("t", real=True)
    poly = sp.Poly(a*(t-r)*(t-s), t, domain=sp.QQ)
    parts = solve_poly_inequality(poly, "==" if op == "=" else op)
    pieces = []
    for part in parts:
        if isinstance(part, sp.FiniteSet):
            pieces.extend(f"[{value},{value}]" for value in part)
        elif isinstance(part, sp.Interval):
            lo = "-inf" if part.start == -sp.oo else str(part.start)
            hi = "inf" if part.end == sp.oo else str(part.end)
            pieces.append(("(" if part.left_open else "[") + f"{lo},{hi}" + (")" if part.right_open else "]"))
        else:
            assert part == sp.EmptySet
    solution = " ∪ ".join(pieces) or "t!=t"
    quadratic = f"({a})*t^2+({-a*(r+s)})*t+({a*r*s})"
    prepared = Verifier(variable="t", answer_type="interval").prepare(solution)
    assert prepared.verify(quadratic + op + "0").equivalent is True
    opposite = {"=": "!=", "!=": "=", ">": "<=", "<=": ">", "<": ">=", ">=": "<"}[op]
    verdict, witness = prepared.inspect(quadratic + opposite + "0")
    assert verdict.equivalent is False and witness.variable == "t"
    point = Fraction(witness.value)
    inside = OPS[op](a*(point-r)*(point-s), 0)
    assert (witness.in_expected, witness.in_actual) == (inside, not inside)
