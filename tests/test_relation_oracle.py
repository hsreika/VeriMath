"""A complete independent decision procedure for two finite affine chains."""
from fractions import Fraction
from itertools import pairwise
import operator
from hypothesis import given, settings, strategies as st
from verimath import verify

OPS = {"<": operator.lt, "<=": operator.le, "=": operator.eq, "!=": operator.ne,
       ">=": operator.ge, ">": operator.gt}
term = st.tuples(st.integers(-3, 3), st.integers(-5, 5))


@st.composite
def chains(draw):
    terms = draw(st.lists(term, min_size=2, max_size=5))
    ops = draw(st.lists(st.sampled_from(list(OPS)), min_size=len(terms)-1, max_size=len(terms)-1))
    return terms, ops


def source(chain):
    terms, ops = chain
    fragments = [f"({a}*x+{b})" for a,b in terms]
    return fragments[0] + "".join(op+t for op,t in zip(ops,fragments[1:],strict=True))


def holds(chain, x):
    terms, ops = chain
    values = [a*x+b for a,b in terms]
    return all(OPS[op](a,b) for op,(a,b) in zip(ops,pairwise(values),strict=True))


def critical_points(chain):
    return {Fraction(d-b, a-c) for (a,b),(c,d) in pairwise(chain[0]) if a != c}


@settings(derandomize=True, max_examples=350, deadline=None)
@given(chains(), chains())
def test_against_exact_cell_decomposition(left, right):
    cuts = sorted(critical_points(left) | critical_points(right))
    probes = set(cuts)
    if cuts:
        probes.update([cuts[0]-1,cuts[-1]+1])
        probes.update((a+b)/2 for a,b in pairwise(cuts))
    else:
        probes.add(0)
    # An affine sign can only change at a root. Each open cell plus every
    # boundary is tested exactly, including punctures and isolated singletons.
    equivalent = all(holds(left,x)==holds(right,x) for x in probes)
    assert verify(source(left),source(right)).equivalent is equivalent
