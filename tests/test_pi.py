"""Independent expansions and wrong-answer controls for exact constants with pi."""
import pytest
import sympy as sp
from hypothesis import given, settings, strategies as st

from verimath import Verifier, verify


@settings(max_examples=80, derandomize=True, deadline=None)
@given(st.integers(-8, 8), st.integers(1, 9), st.integers(2, 20),
       st.integers(1, 3), st.integers(0, 2))
def test_pi_identities_and_perturbations(a, b, d, n, k):
    source = f"(({a}*pi+sqrt({d}))^{n})/(({b}+sqrt(2))*pi^{k})"
    exact = (a*sp.pi + sp.sqrt(d))**n / ((b + sp.sqrt(2))*sp.pi**k)
    # SymPy prints negative powers as divisions with positive exponents.
    expanded = str(sp.expand(sp.radsimp(exact))).replace("**", "^")
    ref = Verifier().prepare(source)
    assert ref.verify(expanded).equivalent is True
    assert ref.verify(f"({expanded})+1/1000000").equivalent is False


def test_pi_grammar_domains_and_public_routes():
    cases = [
        (r"39\pi-\frac{13\sqrt{3}}{2}", "13*(6π-sqrt(3))/2"),
        (r"\frac{3}{2}\pi", "3*pi/2"),
        (r"\pi\sqrt{8}", r"2*\sqrt{2}\pi"),
        (r"(1+sqrt(2))π", "pi+pi*sqrt(2)"),
        ("1/(pi*(sqrt(3)-sqrt(2)))", "(sqrt(3)+sqrt(2))/pi"),
        ("pi/pi*x", "x"), ("(pi-pi)^2", "0"), ("pi^0", "1"),
    ]
    v = Verifier(workers=2)
    assert all(r.equivalent for r in v.verify_batch(cases))
    for a, b in cases:
        assert v.prepare(a).compare(v.prepare(b)).equivalent is True
    assert verify("pi", "3.141592653589793").equivalent is False
    assert verify("pi", "22/7").equivalent is False
    assert verify("sqrt(10)", "pi").equivalent is False
    assert verify("1", "pi/(pi-pi)").status == "inconclusive"
    assert verify("1", "sqrt(pi)").equivalent is False
    assert verify("sqrt(pi)", "pi/sqrt(pi)").equivalent is True
    for expr in ("sqrt(pi)+1", "1/(1+pi)", "pi*x", "1/2pi", "1/2π", "pine", r"\piano", "pi<4"):
        assert verify("1", expr).equivalent is None
    assert Verifier(degree=2).verify("1", "(1/pi)^3").status == "resource_limit_exceeded"
    assert Verifier(degree=0).verify("1", "pi").status == "resource_limit_exceeded"
    assert Verifier(answer_type="set").verify("{pi/2,π/2,0}", "{0,pi/2}").equivalent is True
    assert Verifier(answer_type="tuple").verify("(π,1)", "(1,π)").equivalent is False
    assert Verifier(abs_tol=".1").verify("3.14", "pi").equivalent is True


def test_completion_preserves_the_whole_pi_expression():
    v = Verifier(completion=True)
    assert v.verify("pi/5", r"Thus \(\boxed{\dfrac{\pi}{5}}\).").equivalent is True
    for text in (r"Final: pi \boxed{3}", r"Final: π \boxed{3}", r"Final: \pi \boxed{3}",
                 r"Final: \boxed{3}\pi", r"Final: $2\boxed{\pi}$"):
        assert v.verify("3", text).equivalent is None


@pytest.mark.parametrize("power", [-3, -1, 1, 2, 3])
def test_principal_root_of_common_even_pi_power(power):
    v = Verifier()
    p = f"pi^({power})"
    q = f"pi^({2*power})"
    for factor, root in [("9", "3"), ("2", "sqrt(2)"),
                         ("3+2*sqrt(2)", "1+sqrt(2)"),
                         ("3-2*sqrt(2)", "sqrt(2)-1")]:
        radicand = f"sqrt(({factor})*{q})"
        expected = f"({root})*{p}"
        assert v.verify(expected, radicand).equivalent is True
        assert v.prepare(radicand).verify(expected).equivalent is True
        assert v.verify(f"-({expected})", radicand).equivalent is False

    z = Verifier(answer_type="complex")
    assert z.verify(f"5*{p}", f"abs((3+4i)*{p})").equivalent is True
    assert z.verify(f"(2-i)*{p}", f"sqrt((3-4i)*{q})").equivalent is True
    assert z.verify(f"-i*{p}", f"sqrt(-{q})").equivalent is False
    assert v.verify(f"sqrt(sqrt(3))*{p}", f"sqrt(sqrt(3)*{q})").equivalent is True

    assert v.verify(p, f"sqrt(1+{q})").equivalent is False
    assert v.verify(p, f"sqrt({q}*pi)").equivalent is False
    assert v.verify(f"{p}*sqrt(pi)", f"sqrt({q}*pi)").equivalent is True
    for bad in [f"sqrt(-2*{q})", f"sqrt({q}/({p}-{p}))"]:
        assert v.verify(p, bad).equivalent is None

    # The original power is checked before the square root can lower it.
    small = Verifier(degree=abs(power))
    assert small.verify(p, f"sqrt({q})").status == "resource_limit_exceeded"
