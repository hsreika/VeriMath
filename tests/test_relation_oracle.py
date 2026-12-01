"""Exact oracle using the affine branches on each side of an absolute-value kink."""
from fractions import Fraction
from itertools import pairwise
import operator

from hypothesis import given, settings, strategies as st
from verimath import verify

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
