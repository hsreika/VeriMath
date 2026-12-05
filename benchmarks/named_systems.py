"""Replay explicit tuple assignments on development and benchmark exact rational system keys."""
from fractions import Fraction
from hashlib import sha256
from math import isqrt
import json
import platform
import random
import re
import subprocess
import sys
from pathlib import Path

from verimath import Verifier, _native

from trig import worker


def task_solutions(problem):
    if "100a\\plus{}b" in problem and "201a\\plus{}b" in problem and "two decimal digits" in problem:
        return ("a", "b"), {(a, b) for a in range(10, 100) for b in range(10, 100)
                            if all(isqrt(n)**2 == n for n in (100*a + b, 201*a + b))}
    if "x^{2}+p x+q=0" in problem and "prime numbers" in problem and "distinct solutions" in problem:
        # The two integer roots must be -1 and -q. Hence p=q+1; prime parity forces q=2.
        return ("p", "q"), {(3, 2)}
    if all(s in problem for s in ("2x^3 + 3x - 7", r"\frac{x^3}{1 - x}", "p C^{-1}(q)")):
        import sympy as sp
        x = sp.Symbol("x")
        cubic = sp.Poly(2*x**3 + 3*x - 7, x, domain="QQ")
        if not cubic.is_irreducible:
            raise ValueError("coefficient matching needs the minimal polynomial")
        # u=C^-1(q) satisfies u^3+q*u-q=0. Substitution x=p*u and
        # comparison of monic cubics gives q*p^2=3/2 and q*p^3=7/2.
        _, _, linear, constant = cubic.monic().all_coeffs()
        p = -constant/linear
        q = linear/p**2
        if not (cubic.eval(0) < 0 < cubic.eval(p) and q > 0):
            raise ValueError("candidate falls outside the positive branch")
        return ("p", "q"), {(p, q)}
    raise ValueError("new source question needs independent mathematical review")


def audit(entry):
    from coordinate_gap_screen import entries
    from radicals import final_box
    text = entry["actual"]
    box = final_box(text)
    names, allowed = task_solutions(entry["problem"])
    left = re.fullmatch(r"\s*\(([^()]+)\)\s*=\s*(.+)\s*", entry["expected"], re.S)
    if left is None or tuple(s.strip() for s in left[1].split(",")) != names:
        raise ValueError("reference field names disagree with the source")
    key, candidate = entries(left[2]), entries(box) if box else None
    if entry["after"] != "equivalent" or {key} != allowed or candidate != key:
        raise ValueError("independent exact entries or task solution disagree")
    heading = text[:text.rindex(r"\boxed{")].rstrip()
    names_before_box = re.search(
        r"(?i)(?:ordered pair|only pair|pair)\s+\\\(\(([^()]+)\)\\\)"
        r"(?: that satisfies the (?:conditions|equation))? is\s*:?\s*(?:\\\(|\\\[|\$+)?\s*$", heading)
    if names_before_box is None or tuple(s.strip() for s in names_before_box[1].split(",")) != names:
        raise ValueError("the submission does not declare the coordinate order")
    grader = Verifier(completion=True)
    begin, close, visible = text.partition("</think>")
    if not close:
        begin, visible = "", text
    changed_key = "(" + ",".join(reversed(names)) + ")=" + left[2]
    if grader.verify(changed_key, text).equivalent is not None:
        raise ValueError("renamed fields received a decision")
    for conflict in ("Final answer: 0.", "Only when the extra constraint holds.",
                     r"The ordered pair \((u,v)\) is \((0,0)\)."):
        if grader.verify(entry["expected"], begin + close + "\n" + conflict + "\n" + visible).equivalent is not None:
            raise ValueError("conflicting or restricted history received a decision")


def system_rows():
    rng = random.Random(1729)
    rows = []
    for _ in range(24):
        # Build a nonsingular matrix independently, then solve with Cramer's rule.
        while True:
            a, b, c, d = [rng.randint(-8, 8) for _ in range(4)]
            det = a*d - b*c
            if det:
                break
        u, v = rng.randint(-10, 10), rng.randint(-10, 10)
        x, y = Fraction(d*u - b*v, det), Fraction(a*v - c*u, det)
        key = rf"\begin{{cases}}{a}*x+({b})*y={u}\\{c}*x+({d})*y={v}\end{{cases}}"
        rows.extend([(key, f"(y,x)=({y},{x})", True),
                     (key, f"x={x + 1}, y={y}", False), (key, key, None)])
    rng.shuffle(rows)
    return rows


# A restricted benchmark adapter for the printed two-by-two workload.
# It uses SymPy's public exact solver and accepts only the submitted forms
# generated above. This is not a general-purpose TeX parser.
def sympy_adapter():
    import sympy as sp
    equation = re.compile(r"(-?\d+)\*x\+\((-?\d+)\)\*y=(-?\d+)")
    rational = r"(-?\d+(?:/[1-9]\d*)?)"
    fields = re.compile(rf"x={rational}, y={rational}")
    tuple_yx = re.compile(rf"\(y,x\)=\({rational},{rational}\)")
    def grade(key, submitted):
        body = key.removeprefix(r"\begin{cases}").removesuffix(r"\end{cases}")
        rows = [tuple(map(int, equation.fullmatch(row).groups())) for row in body.split(r"\\")]
        matrix = sp.Matrix([r[:2] for r in rows])
        rhs = sp.Matrix([r[2] for r in rows])
        solution, = sp.linsolve((matrix, rhs))
        if matched := fields.fullmatch(submitted):
            actual = tuple(map(sp.Rational, matched.groups()))
        elif matched := tuple_yx.fullmatch(submitted):
            actual = tuple(map(sp.Rational, reversed(matched.groups())))
        else:
            return None
        return tuple(solution) == actual
    return grade


def measure(engine):
    rows = json.load(sys.stdin)
    if engine == "sympy":
        grade = sympy_adapter()
    else:
        verifier = Verifier(assignments="x,y", workers=1, cache_size=0)
        def grade(a, b):
            return verifier.verify(a, b).equivalent
    observations = [grade(a, b) for a, b, _ in rows]
    if all(z is None for z in observations):
        if engine == "sympy":
            raise ValueError("reference solver abstained on all inputs")
    elif any(z != expected for z, (_, _, expected) in zip(observations, rows, strict=True)):
        raise ValueError("decision-level independent oracle disagrees")
    print(json.dumps(worker(engine, rows, 21, grade)))


def rank_checks():
    import sympy as sp
    rng = random.Random(127)
    checked = 0
    for n in range(1, 9):
        names = "abcdefgh"[:n]
        verifier = Verifier(assignments=",".join(names), work=1000000, tokens=4096)
        for trial in range(18):
            m = min(16, max(1, n + trial % 3 - 1))
            rows = [[rng.randrange(-4, 5) for _ in range(n)] for _ in range(m)]
            if n > 1 and trial % 4 == 0:
                for row in rows:
                    row[0] = row[-1]
            solution = [rng.randint(-5, 5) for _ in range(n)]
            vector = [sum(a*b for a, b in zip(row, solution, strict=True)) for row in rows]
            if trial % 5 == 0:
                vector[-1] += 1
            a, b = sp.Matrix(rows), sp.Matrix(vector)
            rank = a.rank()
            unique = rank == n and a.row_join(b).rank() == n
            equations = ["+".join(f"({v})*{name}" for v, name in zip(row, names, strict=True)) + f"={rhs}"
                         for row, rhs in zip(rows, vector, strict=True)]
            key = r"\begin{cases}" + r"\\".join(equations) + r"\end{cases}"
            submitted = ",".join(f"{name}={v}" for name, v in zip(names, solution, strict=True))
            desired = bool(a * sp.Matrix(solution) == b) if unique else None
            result = verifier.verify(key, submitted)
            if result.equivalent is not desired or (not unique and result.side != "expected"):
                raise ValueError((n, trial, rank, desired, result.status))
            checked += 1
    return checked


def timings(previous):
    from development_delta import interleaved_scalar_timings
    from openr1_compare import digest
    rows = system_rows()
    data = json.dumps(rows).encode()
    results = {}
    for name, exe, engine in (("previous", previous, "verimath"), ("development", sys.executable, "verimath"),
                              ("sympy_linsolve", sys.executable, "sympy")):
        results[name] = json.loads(subprocess.check_output([exe, Path(__file__), "--worker", engine],
                                                          input=data, timeout=180))
    if results["previous"]["outcomes"] != {"abstained": 72} or any(
            results[k]["outcomes"] != {"correct": 48, "abstained": 24} for k in ("development", "sympy_linsolve")):
        raise ValueError("system comparison changed")
    controls = [(f"(x+{i})^2", f"x^2+{2*i}x+{i*i+int(not same)}", same)
                for i in range(1, 17) for same in (True, False)]
    random.Random(1729).shuffle(controls)
    return dict(platform=platform.platform(), python=platform.python_version(), native_sha256=digest(_native.__file__),
                rounds=21, expected={"accept": 24, "reject": 24, "review": 24},
                corpus_sha256=sha256(data).hexdigest(), independent_rank_checks=rank_checks(),
                systems=results, **interleaved_scalar_timings(previous, controls))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--worker":
        measure(sys.argv[2])
    else:
        from development_delta import run_comparison
        run_comparison(__doc__, audit, timings)
