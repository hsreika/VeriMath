"""Check real solution sets for absolute-value and polynomial predicates independently."""
from fractions import Fraction
from itertools import pairwise
import operator
from math import isqrt

from hypothesis import given, settings, strategies as st
from verimath import Verifier, verify
import sympy as sp


@settings(derandomize=True, deadline=None, max_examples=75)
@given(st.sampled_from([3, 4, 5]), st.sampled_from([2, 3, 5, 7]),
       st.integers(-3, 3), st.integers(1, 5), st.integers(1, 3), st.booleans())
def test_real_equations_without_explicit_endpoints(degree, prime, shift, delta, mult, exclude):
    # Eisenstein's criterion gives irreducible factors of degree > 2.
    # The extra square plus delta has no real roots. A new integer root
    # must change the set, even when it has even multiplicity.
    x = sp.Symbol("x")
    p = x**degree - prime
    q = -p**mult * ((x-shift)**2 + delta)
    op = "!=" if exclude else "="
    key = f"x^{degree}{op}{prime}"
    same = f"{sp.expand(q)}{op}0".replace("**", "^")
    extra = f"{sp.expand(q*(x-shift)**2)}{op}0".replace("**", "^")
    grade = Verifier(answer_type="interval")
    for text, truth in [(same, True), (extra, False)]:
        assert grade.verify(key, text).equivalent is truth
        assert grade.verify(text, key).equivalent is truth


@settings(derandomize=True, deadline=None, max_examples=96)
@given(st.sampled_from([-3, -2, 2, 3, 5]), st.integers(-4, 6), st.integers(-2, 2),
       st.integers(1, 3), st.sampled_from(["<", ">", "<=", ">="]), st.booleans())
def test_unlisted_inequality_boundaries_against_rational_cells(c, d, k, m, op, negate):
    # z = x^3 sends the whole real line bijectively to itself. In z the
    # three possible boundaries are rational, including the extra x = k.
    bounds = sorted({c, d, k**3})
    probes = [bounds[0]-1, bounds[-1]+1, *bounds]
    probes.extend(Fraction(a+b, 2) for a, b in pairwise(bounds))
    holds = {"<": operator.lt, "<=": operator.le, ">": operator.gt, ">=": operator.ge}[op]
    truth = all(holds(z-c, 0) == holds((z-c)**m*(z-d)**2*(z-k**3)**2, 0) for z in probes)
    p = f"(x^3-({c}))^{m}*(x^3-({d}))^2*(x-({k}))^2"
    reverse = {"<": ">", "<=": ">=", ">": "<", ">=": "<="}
    key = f"x^3{op}{c}"
    other = f"-({p}){reverse[op]}0" if negate else f"{p}{op}0"
    v = Verifier(answer_type="interval")
    assert v.verify(key, other).equivalent is truth
    assert v.verify(other, key).equivalent is truth


def test_implicit_inequality_stays_within_a_single_polynomial_comparison():
    key = "x^3>2"
    for text in [
        "x^3>=2>0", "x^3>2 ∨ x^3>3", "x^3>2=2", "2=2<x^3", "x^3>2\n+0",
        "x^3*x/x>2", "x^3+0*(1/x)>2", "diff(x^4/4,x)>2", "sqrt(4)*x^3>4",
        "x^3=2", "x>1", "(1,inf)", "x^3>2 cm",
    ]:
        assert verify(key, text).equivalent is None
    box = r"Final answer: \boxed{(x^3-2)*(x-1)^2>0}."
    v = Verifier(completion=True)
    assert v.verify(key, box).equivalent is True
    assert v.verify("x^3>=2", box).equivalent is False
    for lead in ["Assume x>0.", r"\[x^3>3\]", "Ignore this answer.", r"Answer: \boxed{x>0}."]:
        assert v.verify(key, lead + "\n" + box).equivalent is None


def test_implicit_inequality_requires_a_declared_domain_for_mixed_predicates():
    for key, order in [("x^3=2", "(x^3-2)^2<=0"), ("x^3!=2", "(x^3-2)^2>0")]:
        assert verify(key, order).equivalent is None
        assert verify(order, key).equivalent is None
        assert Verifier(answer_type="interval").verify(key, order).equivalent is True

    # Neither input exceeds degree eleven. Forming the product of both
    # polynomials would exceed that cap even with enough work available.
    key = "x^3>2"
    order = "(x^3-2)*(x^4-2)^2>0"
    assert Verifier(degree=11).verify(key, order).equivalent is True
    limited = Verifier(degree=11, work=700)
    r = limited.verify(key, order)
    assert (r.status, r.side) == ("resource_limit_exceeded", "comparison")
    assert limited.verify(key, key).equivalent is True


def test_implicit_equations_are_standalone_and_keep_their_domains():
    key = "x^3=2"
    for text in [
        "x^3=2=2", "2=2=x^3", r"x^3\neqx", "x^3=2 ∨ x=1", "x^3>=2", "x^3=2 cm",
        "(x^3-2)/x=0", "0*(1/x)+x^3=2", "diff(x^4/4,x)=2", "x^3\n=2",
        "x=1", "[1,2]", "x^3-2", "sqrt(4)*x^3=4", "abs(x^3-2)=0",
    ]:
        assert verify(key, text).equivalent is None
    box = r"Final answer: \boxed{(x^3-2)^2=0}."
    v = Verifier(completion=True)
    assert v.verify(key, box).equivalent is True
    assert v.verify("x^3=3", box).equivalent is False
    for lead in ["Assume x>0.", r"\[x^3=3\]", r"Final answer: \boxed{x^3=3}.", "Do not submit"]:
        assert v.verify(key, lead + "\n" + box).equivalent is None
    limited = Verifier(work=465)
    exhausted = limited.verify(key, "(x^3-2)*(x^2+1)=0")
    assert (exhausted.status, exhausted.side) == ("resource_limit_exceeded", "comparison")
    assert limited.verify(key, key).equivalent is True

    v = Verifier(variable="θ")
    eq = "(θ^3-2)^2≠0"
    for a, b, side in [("θ=1", eq, "actual"), (eq, "θ=1", "expected")]:
        r = v.verify(a, b)
        assert (r.status, r.side) == ("unsupported_expression", side)
        assert r.offset == eq.encode().index("≠".encode())


@settings(derandomize=True, deadline=None, max_examples=120)
@given(st.lists(st.integers(-5, 5), min_size=6, max_size=6))
def test_declared_affine_equations_against_independent_solution_sets(coefficients):
    x, y = sp.symbols("x y", real=True)
    a, b, c, d, e, f = coefficients
    def equation(i, j, k):
        return f"{i}*x+({j})*y={k}"
    def solutions(i, j, k):
        return sp.linsolve([i*x + j*y - k], (x, y))
    expected = solutions(a, b, c) == solutions(d, e, f)
    v = Verifier(variables="x,y")
    key = equation(a, b, c)
    assert v.verify(key, equation(d, e, f)).equivalent is expected
    assert v.verify(key, equation(-2*a, -2*b, -2*c)).equivalent is True


@settings(derandomize=True, deadline=None, max_examples=60)
@given(st.integers(-8, 8), st.integers(-8, 8), st.integers(1, 8))
def test_circle_expansion_and_nonproportional_residuals(a, b, radius):
    x, y = sp.symbols("x y")
    p = (x-a)**2 + (y-b)**2 - radius**2
    expanded = str(sp.expand(-3*p)).replace("**", "^")
    key = f"(x-({a}))^2+(y-({b}))^2={radius**2}"
    v = Verifier(variables="x,y", workers=2)
    rows = [(key, f"{expanded}=0"), (key, f"({expanded})^2=0"), (key, f"{expanded}=1")]
    # (a + radius, b) lies on the circle and gives 0 on the scaled side.
    assert [r.equivalent for r in v.verify_batch(rows * 8)] == [True, None, False] * 8
    assert [r.equivalent for r in Verifier().verify_batch(rows)] == [True, None, None]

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


@settings(derandomize=True, max_examples=180, deadline=None)
@given(chains(), chains(), chains(), st.booleans())
def test_logical_grouping_against_exact_cell_decomposition(a, b, c, disjoin_first):
    cuts = sorted(critical_points(a) | critical_points(b) | critical_points(c))
    probes = set(cuts)
    probes.update(interior(lo, hi) for lo, hi in pairwise([None, *cuts, None]))

    # Changing only the parentheses may add an entire cell or one point.
    op, other = (operator.or_, operator.and_) if disjoin_first else (operator.and_, operator.or_)

    def membership(x):
        u, v, w = (holds(chain, x) for chain in (a, b, c))
        return other(op(u, v), w), op(u, other(v, w))

    join, outer = ("∨", "∧") if disjoin_first else ("∧", "∨")
    left = f"({source(a)} {join} {source(b)}) {outer} {source(c)}"
    right = f"{source(a)} {join} ({source(b)} {outer} {source(c)})"
    equivalent = all(u == v for u, v in map(membership, probes))
    result, witness = Verifier().inspect(left, right)
    assert result.equivalent is equivalent
    if equivalent:
        assert witness is None
    else:
        assert witness is not None
        assert membership(Fraction(witness.value)) == (witness.in_expected, witness.in_actual)
        assert witness.in_expected != witness.in_actual


def test_logical_clauses_require_total_real_comparisons():
    grade = Verifier()
    for text in [
        r"x>0\lor 1/x>0", r"x=0\land 0*(1/x)=0", "x=x ∨ x/x=1",
        "x=x ∨ sqrt(x)>0", "x!=x ∧ 1/(x-x)=0", "x=x ∨ 0^(-1)=x",
        "x<1 ∧ y>0", "x=1 ∨ 2", "x=1 ∨ 2=2", "x=0 ∨ x>2 ∧ x<1",
        "x=0 or x>2", r"x=0\lorx>2", "x=0 ∨ (x>2", "x=0 ∨ x>2)",
        "x=0 ∨\nx>2", "x=0 ∨ x>2 cm", "x=0 ∨ diff(x,x)=1",
    ]:
        assert grade.verify("x=x", text).equivalent is None, text
    # The polynomial ring convention applies also at the zeros of the base.
    assert grade.verify("x=x", "x^0=1 ∧ x>=x").equivalent is True
    assert grade.verify("x>0", "x>0 ∧ 0^0*x>0").equivalent is True
    assert grade.verify("x!=0", "x/x=1").equivalent is True
    assert grade.verify("x=x", "x/x=1").equivalent is False
    assert grade.verify("(0,1)", r"x>0\land x<1").equivalent is None


def test_logical_clauses_share_limits_and_keep_original_offsets():
    for limits, text in [
        ({"degree": 2}, "x=x ∨ x^3>0"),
        ({"bits": 8}, "x=x ∨ 257*x>0"),
        ({"tokens": 6}, "x=x ∨ x>0"),
        ({"work": 20}, "x=x ∨ (x-1)^3>0"),
        ({"depth": 2}, "x=x ∨ ((-x>0))"),
    ]:
        grade = Verifier(**limits)
        failure = grade.verify("1", text)
        assert failure.status == "resource_limit_exceeded" and failure.side == "actual"
        assert grade.verify("1", "1").equivalent is True

    assert Verifier(tokens=7, depth=0).verify("x=x", "x=x ∨ x>0").equivalent is True
    # A wedge between numbers is not a logical connective.
    wedge = verify("x=x", r"3\wedge4")
    assert wedge.status == "unsupported_expression" and wedge.offset == 1
    bad = "x=0 ∨ x>1 ∧ x<2"
    assert verify("x=x", bad).offset == len(bad.split("∧")[0].encode())
    grade = Verifier(completion=True)
    final = r"Final answer: \boxed{x=0 ∨ x=2}"
    assert grade.verify("x^2=2*x", final).equivalent is True
    for prefix in ["For x>1,\n", "Final answer: x=1.\n", "Work.\n"]:
        assert grade.verify("x^2=2*x", prefix + final).equivalent is None


@settings(derandomize=True, max_examples=200, deadline=None)
@given(chains(), st.integers(1, 9))
def test_scale_and_reverse(chain, scale):
    terms, ops = chain
    inverse = {"<": ">", "<=": ">=", "=": "=", "!=": "!=", ">=": "<=", ">": "<"}
    scaled = [(a*scale,b*scale,magnitude) for a,b,magnitude in reversed(terms)]
    reversed_chain = scaled, [inverse[op] for op in reversed(ops)]
    assert verify(source(chain), source(reversed_chain)).equivalent is True


def test_polynomial_chains_and_limits():
    v = Verifier(variable="t", answer_type="interval")
    for key, answer in [
        ("0<t^2<4", "(-2,0) ∪ (0,2)"),
        ("-t^2-1<0", "t=t"),
        ("(t-3)^2<0", "t!=t"),
        ("(t-3)^2!=0", "t!=3"),
        ("t^3+t^2<=t^3+1", "[-1,1]"),
        ("t^3=0", "t=0"),
        ("1/t=t", "[-1,-1] ∪ [1,1]"),
        ("1/9*t^2-1/16>=0", "(-inf,-3/4] ∪ [3/4,inf)"),
    ]:
        assert v.verify(key, answer).equivalent is True, (key, answer)
    for actual, mark in [("t^2<=sqrt(2)", "<="), ("t^3=2", "="), ("1/(t^3-2)>0", ">"), ("t^2<= ", "")]:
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


surd_parameters = st.tuples(st.fractions(-5, 5, max_denominator=5),
                            st.fractions(-5, 5, max_denominator=5),
                            st.sampled_from([2, 3, 5, 6, 8, 10, 12, 15, 18]))


@settings(derandomize=True, max_examples=64, deadline=None)
@given(surd_parameters, surd_parameters)
def test_order_and_affine_preimages_of_quadratic_points(first, second):
    import sympy as sp
    v = Verifier(answer_type="interval")

    def point(parameters):
        a, b, d = parameters
        return f"({a})+({b})*sqrt({d})", sp.Rational(a) + sp.Rational(b)*sp.sqrt(d)

    lhs, u = point(first)
    rhs, w = point(second)
    assert v.verify("x=x", f"{lhs}<{rhs}").equivalent is bool(u < w)
    assert v.verify("x=x", f"{lhs}={rhs}").equivalent is bool(u == w)
    if u > w:
        lhs, rhs, u, w = rhs, lhs, w, u
    assert v.verify(f"{lhs}<=x<={rhs}", f"[{lhs},{rhs}]").equivalent is True
    verdict, witness = v.inspect(f"x<({rhs})", f"x<({lhs})")
    assert verdict.equivalent is bool(u == w)
    if u != w:
        x = sp.Rational(witness.value)
        assert u <= x < w and witness.in_expected and not witness.in_actual

    a, b, d = first
    # Squaring a shifted variable yields endpoints a ± |b|√d.
    condition = f"(x-({a}))^2<=({b*b*d})"
    endpoints = f"[({a})-({abs(b)})*sqrt({d}),({a})+({abs(b)})*sqrt({d})]"
    assert v.verify(condition, endpoints).equivalent is True
    assert v.verify(f"abs(2x-({2*a}))<=({2*abs(b)})*sqrt({d})", endpoints).equivalent is True


def test_near_coincident_irrational_boundaries_and_witness_limits():
    v = Verifier(answer_type="interval")
    scale = 10**80
    # Independently enclose sqrt(3)-sqrt(2) using two integer square roots.
    difference = isqrt(3*scale**2) - isqrt(2*scale**2)
    low, high = (Fraction(difference + offset, scale) for offset in (-1, 1))
    left, right = f"({low})+sqrt(2)", f"({high})+sqrt(2)"
    assert v.verify("x=x", f"{left}<sqrt(3)<{right}").equivalent is True
    result, witness = v.inspect(f"x<sqrt(3)", f"x<{left}")
    assert result.equivalent is False and witness.in_expected and not witness.in_actual
    t = Fraction(witness.value)
    assert t > low and (t-low)**2 > 2 and t*t < 3
    result, witness = v.inspect("x^2<=2", "x^2<2")
    assert result.equivalent is False and witness is None
    assert v.verify("x=x", "|2x+1|>1-sqrt(2)").equivalent is True
    assert v.verify("x<1-sqrt(2)", "1-2x>2sqrt(2)-1").equivalent is True
    assert v.verify("x<2", "x in [sqrt(3),sqrt(2)]").status == "inconclusive"
    for value in ("pi", "sqrt(2)+sqrt(3)", "cbrt(2)", "sqrt(sqrt(2))"):
        assert v.verify("x=1", f"x<{value}").status == "unsupported_expression"
    limited = Verifier(work=70, completion=True)
    answer = "题目\nFinal answer: " + r"\boxed{x^2<=2}"
    verdict = limited.verify("x=x", answer)
    assert (verdict.status, verdict.side, verdict.offset) == (
        "resource_limit_exceeded", "actual", answer.encode().index(b"<="))
    assert limited.verify("1", "1").equivalent is True


def _interval_text(solution):
    if solution == sp.EmptySet:
        return "t!=t"
    if solution == sp.S.Reals:
        return "t=t"
    components = solution.args if isinstance(solution, sp.Union) else [solution]
    pieces = []
    for component in components:
        if isinstance(component, sp.FiniteSet):
            pieces.extend(f"[{value},{value}]" for value in component)
        else:
            assert isinstance(component, sp.Interval)
            lo = "-inf" if component.start == -sp.oo else str(component.start)
            hi = "inf" if component.end == sp.oo else str(component.end)
            opening = "(" if component.left_open else "["
            closing = ")" if component.right_open else "]"
            pieces.append(f"{opening}{lo},{hi}{closing}")
    return " ∪ ".join(pieces)


@settings(derandomize=True, max_examples=18, deadline=None)
@given(st.sampled_from([2, 3, 5, 7]), st.sampled_from([2, 3, 5, 7]),
       st.sampled_from([2, 3, 5, 7]), st.booleans(), st.sampled_from([-1, 1]))
def test_rational_predicates_with_quadratic_irrational_roots(a, b, c, repeated, scale):
    from sympy.solvers.inequalities import solve_poly_inequality

    t = sp.Symbol("t", real=True)
    numerator = scale * (t*t-a)**(2 if repeated else 1) * (t*t-b)
    denominator = t*t-c
    poly = sp.Poly(numerator * denominator, t, domain=sp.QQ)
    # Multiplication by the square of the denominator gives this polynomial
    # inequality wherever the original expression is defined. Keep the
    # original denominator roots out of every solution, even after cancellation.
    defined = sp.S.Reals - sp.FiniteSet(*sp.Poly(denominator, t).all_roots())
    n_text = str(sp.expand(numerator)).replace("**", "^")
    d_text = str(sp.expand(denominator)).replace("**", "^")
    v = Verifier(variable="t", answer_type="interval")
    opposite = {"=": "!=", "!=": "=", ">": "<=", "<=": ">", "<": ">=", ">=": "<"}
    for op in OPS:
        solution = sp.Union(*solve_poly_inequality(poly, "==" if op == "=" else op)) & defined
        expected = _interval_text(solution)
        relation = f"({n_text})/({d_text})"
        assert v.verify(expected, relation + op + "0").equivalent is True, (expected, relation, op)
        verdict, witness = v.inspect(expected, relation + opposite[op] + "0")
        assert verdict.equivalent is False and witness is not None
        x = sp.Rational(witness.value)
        assert denominator.subs(t, x) != 0
        inside = bool(OPS[op]((numerator * denominator).subs(t, x), 0))
        assert (witness.in_expected, witness.in_actual) == (inside, not inside)


def test_visible_restrictions_survive_rational_relation_extraction():
    for cfg in ({}, {"answer_type": "interval"}):
        grade = Verifier(completion=True, **cfg)
        for intro in (
            "The solution is defined only for x > 1. Thus ",
            "The domain is x > 1.\nSimplify the expression.\nFinal answer: ",
            "Assume x > 1. Now simplify. Final answer: ",
        ):
            text = intro + r"\boxed{1/x>0}"
            for key in ("x>0", "x<0"):
                result = grade.verify(key, text)
                assert (result.status, result.side) == ("inconclusive", "actual")
        for step in (r"Solve for \(x\):", "Solving for x by dividing both sides gives"):
            assert grade.verify("x>0", step + r" \(x>0\). Thus \boxed{1/x>0}").equivalent is True
        assert grade.verify("x>0", r"Solve for x > 1. Final answer: \boxed{1/x>0}").equivalent is None
        actual = r"<think>For x > 1.</think>Thus \boxed{1/x>0}"
        assert grade.verify("x>0", actual).equivalent is True
        assert grade.verify("x<0", actual).equivalent is False


def test_long_rational_sum_and_high_multiplicity_use_bounded_work():
    v = Verifier(answer_type="interval", degree=128, cache_size=0)
    expr = "+".join(["x/x"] * 180) + "=180"
    assert v.verify("x!=0", expr).equivalent is True
    assert v.verify("x=x", expr).equivalent is False
    assert v.verify("x=1", "(x-1)^128=0").equivalent is True
    assert v.verify("x>=1", "(x-1)^127>=0").equivalent is True
    assert v.verify("x=x", "(x-1)^128>=0").equivalent is True
    assert v.verify("x!=1", "(x-1)^128>0").equivalent is True
    assert v.verify("x=0", "(x-1)^129=0").status == "resource_limit_exceeded"


@settings(derandomize=True, deadline=None, max_examples=90)
@given(st.lists(st.integers(-5, 5), min_size=6, max_size=6))
def test_quadratic_sets_under_invertible_affine_coordinate_changes(coefficients):
    a, b, c, d, e, f = coefficients
    if a*e == b*d:
        return
    # Every (u,v) witness has a real preimage because the rows are independent.
    u = f"({a}*x+({b})*y+({c}))"
    v = f"({d}*x+({e})*y+({f}))"
    grade = Verifier(variables="x,y", cache_size=0)
    for first, second in [
        (f"{u}=1", f"({u}-1)^2=0"),
        (f"{u}^2+{v}^2=0", f"({u}+{v})^2+2*{u}^2=0"),
        (f"{u}^2+{v}^2=-1", f"({v}+1)^2=-2"),
    ]:
        assert grade.verify(first, second).equivalent is True
        assert grade.verify(second, first).equivalent is True
    for first, second in [
        (f"{u}^2={v}", f"{u}^2=2*{v}"),  # (1,1)
        (f"{u}*{v}=1", f"{u}*{v}=-1"),  # (1,1)
        (f"{u}^2=1", f"{u}=1"),  # (-1,0)
        (f"{u}^2+{v}^2=0", f"{u}^2+({v}-1)^2=0"),  # (0,0)
        (f"{u}^2+{v}^2=1", f"{u}^2+{v}^2=-1"),  # (1,0)
    ]:
        assert grade.verify(first, second).equivalent is False
        assert grade.verify(second, first).equivalent is False


@settings(derandomize=True, deadline=None, max_examples=90)
@given(st.integers(-8, 8), st.integers(1, 9), st.sampled_from(tuple(OPS)))
def test_principal_root_predicates_over_rational_cells(shift, width, op):
    # For t = x - shift in [0,width²], the intersections of sqrt(t)
    # and t/width are 0 and width². Sample each exact cell and
    # endpoint using SymPy, then express the selected cells as intervals.
    key = f"sqrt(x-({shift})){op}(x-({shift}))/{width}"
    edge = shift + width**2
    pieces = []
    for value, cell in [
        (shift, f"[{shift},{shift}]"),
        (sp.Rational(shift + edge, 2), f"({shift},{edge})"),
        (edge, f"[{edge},{edge}]"),
        (edge+1, f"({edge},inf)"),
    ]:
        t = sp.Rational(value-shift)
        if OPS[op](sp.sqrt(t), t/width):
            pieces.append(cell)
    expected = " ∪ ".join(pieces) or "x!=x"
    v = Verifier(answer_type="interval")
    assert v.verify(expected, key).equivalent is True
    extra = f"[{shift-1},{shift-1}]"
    wrong = f"{extra} ∪ {expected}" if pieces else extra
    assert v.verify(wrong, key).equivalent is False


@settings(derandomize=True, deadline=None, max_examples=90)
@given(st.integers(1, 8), st.integers(-5, 5), st.integers(1, 7),
       st.sampled_from([2, 3, 5, 6, 7, 10, 11]), st.booleans())
def test_signed_affine_roots_at_quadratic_boundaries(slope, offset, q, d, decreasing):
    slope = -slope if decreasing else slope
    c = q + sp.sqrt(d)
    zero = sp.Rational(-offset, slope)
    end = sp.expand((c**2-offset)/slope)
    low, high = (end, zero) if decreasing else (zero, end)
    pred = f"-sqrt({slope}*x+({offset}))>=-({c})"
    v = Verifier(answer_type="interval", cache_size=0)
    assert v.verify(f"[{low},{high}]", pred).equivalent is True
    # Toggle only the irrational boundary.
    near = f"({low},{high}]" if decreasing else f"[{low},{high})"
    result, witness = v.inspect(near, pred)
    assert result.equivalent is False and witness is None
