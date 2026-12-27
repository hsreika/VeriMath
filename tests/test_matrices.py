"""Check exact matrix operations with an independent rational implementation."""
from fractions import Fraction
from random import Random

import pytest

from verimath import Verifier


def render(rows):
    return r"\begin{pmatrix}" + r"\\".join("&".join(map(str, row)) for row in rows) + r"\end{pmatrix}"


def multiply(left, right):
    return [[sum(a*b for a, b in zip(row, col, strict=True))
             for col in zip(*right)] for row in left]


def identity(size):
    return [[Fraction(i == j) for j in range(size)] for i in range(size)]


def repeated_power(matrix, exponent):
    result = identity(len(matrix))
    for _ in range(exponent):
        result = multiply(result, matrix)
    return result


def invertible_pair(size, rng):
    # A and its independent inverse are constructed by elementary row/column
    # operations, before the verifier sees either of them.
    a, inv = identity(size), identity(size)
    for _ in range(size + 4):
        i = rng.randrange(size)
        if size == 1 or rng.randrange(3) == 0:
            factor = Fraction(rng.choice([-3, -2, -1, 1, 2, 3]), rng.randrange(1, 4))
            a[i] = [factor * value for value in a[i]]
            for row in inv:
                row[i] /= factor
        else:
            j = rng.choice([j for j in range(size) if j != i])
            if rng.randrange(2) == 0:
                a[i], a[j] = a[j], a[i]
                for row in inv:
                    row[i], row[j] = row[j], row[i]
            else:
                factor = Fraction(rng.randrange(-3, 4), rng.randrange(1, 4))
                a[i] = [v + factor*w for v, w in zip(a[i], a[j], strict=True)]
                for row in inv:
                    row[j] -= factor * row[i]
    unit = identity(size)
    assert multiply(a, inv) == multiply(inv, a) == unit
    return a, inv


def test_ordered_rectangular_products():
    rng = Random(20261205)
    grade = Verifier(answer_type="matrix", cache_size=0)
    for m in range(1, 4):
        for n in range(1, 4):
            for k in range(1, 4):
                def entries(rows, cols):
                    return [[Fraction(rng.randrange(-9, 10), rng.randrange(1, 6))
                             for _ in range(cols)] for _ in range(rows)]
                left, right = entries(m, n), entries(n, k)
                product = multiply(left, right)
                expr = render(left) + "*" + render(right)
                assert grade.verify(render(product), expr).equivalent is True
                product[-1][-1] += 1
                assert grade.verify(render(product), expr).equivalent is False


def test_bounds_include_intermediates_and_original_locations():
    unit = render([[1]])
    grade = Verifier(answer_type="matrix")
    full = render([[1]*8]*8)
    assert grade.verify(full, full).equivalent is True
    for candidate in [full+"+"+unit, render([[1]]*9)+"*"+render([[1]*9])]:
        result = grade.verify(unit, candidate)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual")
    for options, candidate in [({"depth": 2}, "((("+unit+")))"),
                               ({"tokens": 4}, render([[1, 2]])),
                               ({"bits": 8}, render([["2^20"]])),
                               ({"work": 100}, full)]:
        result = Verifier(answer_type="matrix", **options).verify(unit, candidate)
        assert result.status == "resource_limit_exceeded"
    submitted = "Résumé.\nFinal answer: " + r"\boxed{" + render([[1, 2], [3]]) + "}"
    result = Verifier(completion=True).verify(unit, submitted)
    assert result.side == "actual"
    assert result.offset == submitted.encode().index(rb"\end")


def test_declared_domain_and_prepared_comparison():
    grade = Verifier(answer_type="matrix")
    row, col = render([[1, 2]]), render([[1], [2]])
    assert grade.prepare(row).compare(grade.prepare(col)).equivalent is False
    auto = Verifier()
    assert auto.prepare(row).compare(auto.prepare(col)).equivalent is None
    assert grade.verify(r"\begin{pmatrix}1&\end{pmatrix}", row).side == "expected"
    for options in [{"variable": "x"}, {"choices": "AB"}, {"unit": "m"}, {"abs_tol": ".01"}]:
        with pytest.raises(ValueError):
            Verifier(answer_type="matrix", **options)


def test_matrix_transpose_preserves_rectangular_orientation():
    grade = Verifier(answer_type="matrix")
    auto = Verifier()
    rows = [[Fraction(1, 2), -2, 3], [4, 5, -1]]
    matrix = render(rows)
    transposed = render(list(zip(*rows)))
    for postfix in ("^T", "^{T}", r"^\top", r"^{\top}", "^(T)"):
        actual = matrix + postfix
        assert grade.verify(transposed, actual).equivalent is True
        assert auto.verify(transposed, actual).equivalent is True
        assert grade.prepare(actual).compare(grade.prepare(transposed)).equivalent is True
        assert grade.verify(matrix, actual).equivalent is False
        assert auto.verify(matrix, actual).equivalent is None
    assert grade.verify(matrix, f"({matrix}^T)^T").equivalent is True
    assert grade.verify(render([[1], [2], [3]]), render([[1, 2, 3]]) + "^T").equivalent is True
    assert grade.verify(render([[1, 2, 3]]), render([[1], [2], [3]]) + "^{T}").equivalent is True


def test_matrix_postfix_binding_and_substitution_identities():
    grade = Verifier(answer_type="matrix")
    a = [[1, 2], [3, 5]]
    b = [[2, 1], [-1, 4]]
    A, B = render(a), render(b)
    product = multiply(a, b)
    whole_transpose = render(list(zip(*product)))
    right_transpose = render(multiply(a, list(zip(*b))))
    assert whole_transpose != right_transpose
    grouped = rf"\left({A}*{B}\right)^{{\top}}"
    assert grade.verify(whole_transpose, grouped).equivalent is True
    assert grade.verify(right_transpose, A + "*" + B + "^T").equivalent is True
    assert grade.verify(whole_transpose, A + B + "^T").equivalent is False
    assert grade.verify(whole_transpose, B + "^T*" + A + "^T").equivalent is True
    assert grade.verify(right_transpose, grouped).equivalent is False

    whole_square = render(multiply(product, product))
    right_square = render(multiply(a, multiply(b, b)))
    assert whole_square != right_square
    assert grade.verify(whole_square, f"({A}*{B})^2").equivalent is True
    assert grade.verify(right_square, A + "*" + B + "^2").equivalent is True
    assert grade.verify(whole_square, A + B + "^2").equivalent is False

    # Both example matrices are nonsymmetric and invertible. The order in
    # the substituted inverse and transpose expressions is meaningful.
    assert grade.verify(f"({A}*{B})^{{-1}}", B + "^{-1}*" + A + "^{-1}").equivalent is True
    assert grade.verify(f"({A}*{B})^{{-1}}", A + "^{-1}*" + B + "^{-1}").equivalent is False
    assert grade.verify(f"({A}^{{-1}})^T", f"({A}^T)^{{-1}}").equivalent is True


def test_generated_exact_matrix_powers_and_inverses():
    rng = Random(20261226)
    grade = Verifier(answer_type="matrix", cache_size=0)
    auto = Verifier(cache_size=0)
    for size in range(1, 5):
        for _ in range(5):
            a, inv = invertible_pair(size, rng)
            matrix = render(a)
            for exponent in (-3, -1, 0, 1, 2, 5):
                expected = repeated_power(inv if exponent < 0 else a, abs(exponent))
                expr = matrix + f"^{{{exponent}}}"
                key = render(expected)
                assert grade.verify(key, expr).equivalent is True
                assert grade.prepare(key).compare(grade.prepare(expr)).equivalent is True
                expected[-1][-1] += 1
                assert grade.verify(render(expected), expr).equivalent is False
                assert auto.verify(render(expected), expr).equivalent is None
            unit = render(identity(size))
            assert grade.verify(unit, matrix + "^{-1}*" + matrix).equivalent is True
            assert grade.verify(unit, matrix + "*" + matrix + "^-1").equivalent is True
            assert grade.verify(render(repeated_power(inv, 2)), matrix + "^(-2)").equivalent is True
            assert grade.verify(render(repeated_power(a, 2)), matrix + "^+2").equivalent is True

    # A guaranteed zero leading pivot needs a row exchange.
    swapped = render([[0, 2], [3, 4]])
    swapped_inverse = render([[Fraction(-2, 3), Fraction(1, 3)], [Fraction(1, 2), 0]])
    assert grade.verify(swapped_inverse, swapped + "^{-1}").equivalent is True
    a, inv = invertible_pair(8, rng)
    assert grade.verify(render(inv), render(a) + "^{-1}").equivalent is True


def test_matrix_power_domains_and_complete_postfixes():
    grade = Verifier(answer_type="matrix")
    auto = Verifier()
    singular = render([[1, 2], [2, 4]])
    rect = render([[1, 2]])
    unit = render(identity(2))
    assert grade.verify(unit, singular + "^0").equivalent is True
    assert grade.verify(unit, singular + "^{-1}").equivalent is None
    assert grade.verify(unit, f"({singular}^{{-1}})^0").equivalent is None
    for exponent in ("^0", "^1", "^2", "^{-1}"):
        assert grade.verify(rect, rect + exponent).equivalent is None

    radical = render([[0, "sqrt(2)"], ["sqrt(2)", 0]])
    assert grade.verify(render([[2, 0], [0, 2]]), radical + "^2").equivalent is True
    assert grade.verify(radical, radical + "^T").equivalent is True
    assert grade.verify(unit, radical + "^{-1}").equivalent is None
    assert grade.verify(render([[Fraction(1, 2), 0], [0, Fraction(1, 2)]]),
                        f"({radical}^2)^{{-1}}").equivalent is True

    a = render([[1, 2], [3, 4]])
    for bad in (
        "^{T+1}", "^{1/2}", "^{2+3}", "^T^T", "^2^3", "^{T", "^{T)",
        r"^\topology", "^{-1.0}", "^T2", "^{+T}", "^",
    ):
        assert grade.verify(a, a + bad).equivalent is None, bad
    assert grade.verify(render([[2]]), render([[r"2^{\top}"]])).equivalent is None
    assert auto.verify("2", r"2^{\top}").equivalent is None
    assert grade.verify(render([[1]]), "1").equivalent is None


def test_matrix_postfix_limits_and_completion_offsets():
    grade = Verifier(answer_type="matrix")
    unit = render([[1]])
    full = render(identity(8))
    assert grade.verify(full, full + "^T").equivalent is True
    cases = [
        ({}, full + "^T+" + unit),
        ({}, f"({render([[1]]*9)}*{render([[1]*9])})^T"),
        ({"tokens": 6}, unit + "^{2}"),
        ({"tokens": 4}, unit + "^T"),
        ({"depth": 1}, f"({unit}^T)^T"),
        ({"bits": 8}, render([[2]]) + "^20"),
        ({"bits": 8}, render([[1, 127], [127, 126]]) + "^{-1}"),
        ({"degree": 2}, render([["pi"]]) + "^3"),
        ({"work": 100}, unit + "^4294967295"),
        ({}, unit + "^{4294967296}"),
    ]
    for options, candidate in cases:
        result = Verifier(answer_type="matrix", **options).verify(unit, candidate)
        assert result.status == "resource_limit_exceeded", (options, candidate)
        assert result.side == "actual"

    completion = Verifier(completion=True, answer_type="matrix")
    a = render([[1, 2], [3, 4]])
    transposed = render([[1, 3], [2, 4]])
    final = "Final answer: " + r"\boxed{" + a + "^T}"
    assert completion.verify(transposed, final).equivalent is True
    assert completion.prepare(transposed).verify(final).equivalent is True
    prior = r"Earlier answer: \boxed{" + a + "}.\n"
    assert completion.verify(transposed, prior + "\n" + final).equivalent is None
    singular = render([[1, 2], [2, 4]])
    submission = "Résumé.\nFinal answer: " + r"\boxed{" + singular + "^{-1}}"
    result = completion.verify(unit, submission)
    assert result.equivalent is None
    assert result.side == "actual"
    assert result.offset == submission.encode().index(b"^")


def test_determinant_and_trace_are_scalars_of_a_complete_square_matrix():
    v = Verifier()
    m = render([[1, 2], [3, 4]])
    swap = render([[0, 1], [1, 0]])
    pi = render([["pi", 1], [1, "pi"]])
    roots = render([["sqrt(2)", 0], [1, "sqrt(3)"]])
    for expected, actual in [
        ("-2", f"det({m})"), ("-2", rf"\det\left({m}^T\right)"),
        ("-1/2", f"det({m}^(-1))"), ("2", f"det({m}*{swap})"),
        ("0", f"det({render([[2, 4], [3, 6]])})"),
        ("5", f"trace({m})"), ("10", f"tr({m}+{m})"), ("0", f"trace({swap})"),
        ("pi^2-1", f"det({pi})"), ("sqrt(6)", f"det({roots})"),
        ("sqrt(2)+sqrt(3)", f"trace({roots})"),
        ("1", f"det({render(identity(8)[::-1])})"),
    ]:
        assert v.verify(expected, actual).equivalent is True, actual
        assert v.prepare(actual).compare(v.prepare(expected)).equivalent is True
        assert v.verify(f"({expected})+1", actual).equivalent is False
    rect = render([[1, 2]])
    for expr in (f"det({rect})", f"trace({rect})", f"det{m}", f"det({m})+1",
                 f"det({m}){m}", f"tr({m}^T", f"det({m[1:]})", f"det({m}) cm"):
        assert v.verify("0", expr).equivalent is None, expr
    assert Verifier(answer_type="matrix").verify(m, f"det({m})").equivalent is None


def test_matrix_scalar_limits_and_unconditional_heading():
    unit = render([[1]])
    for opts, text in [
        ({"tokens": 5}, f"det({unit})"),
        ({"depth": 1}, f"trace({unit})"),
        ({"bits": 8}, f"det({render([[127, 1], [0, 127]])})"),
        ({"work": 220}, f"det({render(identity(7))})"),
    ]:
        r = Verifier(**opts).verify("1", text)
        assert r.side == "actual" and r.status == "resource_limit_exceeded", (r, text)
    v = Verifier(completion=True)
    box = r"\boxed{det(" + unit + ")}"
    for prefix in ("", "The determinant is ", "Final answer: "):
        assert v.verify("1", prefix + box).equivalent is True
    for prefix in ("The trace is ", "If A is invertible, ", "Answer: 3.\n", "Part (b): "):
        assert v.verify("1", prefix + box).equivalent is None
    assert v.verify("1", box + " + 2").equivalent is None


def render_tuple(entries):
    if len(entries) == 1:
        return f"({entries[0]},)"
    return "(" + ", ".join(map(str, entries)) + ")"


def test_vector_dot_norm_and_squared_norm_exact_rational_properties():
    v = Verifier(cache_size=0)
    rng = Random(2026122601)
    for size in range(1, 8):
        for _ in range(5):
            a = [Fraction(rng.randrange(-6, 7), rng.randrange(1, 7)) for _ in range(size)]
            b = [Fraction(rng.randrange(-6, 7), rng.randrange(1, 7)) for _ in range(size)]
            expected = sum(x*y for x, y in zip(a, b, strict=True))
            squared = sum(x*x for x in a)
            A, B = render_tuple(a), render_tuple(b)
            for left, right in ((A, B), (render([a]), render([[x] for x in b])),
                                (A, render([[x] for x in b]))):
                expr = f"dot({left},{right})"
                assert v.verify(str(expected), expr).equivalent is True
                assert v.verify(str(expected + 1), expr).equivalent is False
            for vector in (A, render([a]), render([[x] for x in a])):
                expr = f"squared_norm({vector})"
                assert v.prepare(expr).compare(v.prepare(str(squared))).equivalent is True
                assert v.verify(str(squared + 1), expr).equivalent is False
                norm = f"norm({vector})"
                root = f"sqrt({squared})"
                assert v.verify(root, norm).equivalent is True
                assert v.verify(root + "+1", norm).equivalent is False

    for expected, expr in [
        ("5", "norm((3,-4))"),
        ("0", "norm((0,0))"),
        ("3", "norm((-3,))"),
        ("1", "norm((3/5,4/5))"),
        ("sqrt(5)", "norm((sqrt(2),sqrt(3)))"),
        ("-2", "dot((sqrt(2),sqrt(3)),(sqrt(8),-sqrt(12)))"),
        ("pi^2+1", "squared_norm((pi,1))"),
        ("5*pi", "norm((3*pi,4*pi))"),
        ("(sqrt(2)-1)/pi", "norm(((1-sqrt(2))/pi,0))"),
        ("2", "dot((pi,1/pi),(1/pi,pi))"),
        ("11", r"dot\left(\left(1,2\right),(3,4)\right)"),
    ]:
        assert v.verify(expected, expr).equivalent is True, expr
    assert v.verify("-5", "norm((3,-4))").equivalent is False
    assert v.verify("1+sqrt(2)", "norm((1+sqrt(2),0))").equivalent is True
    assert v.verify("sqrt(2)-1", "norm((1-sqrt(2),0))").equivalent is True
    assert v.verify("1-sqrt(2)", "norm((1-sqrt(2),0))").equivalent is False
    assert v.verify("1+sqrt(2)", "norm((1+sqrt(2),1))").equivalent is None


def test_vector_cross_uses_ordered_right_handed_coordinates():
    rng = Random(2026122602)
    tuple_grade = Verifier(answer_type="tuple", cache_size=0)
    matrix_grade = Verifier(answer_type="matrix", cache_size=0)
    auto = Verifier(cache_size=0)
    for a, b in [
        ([1,0,0], [0,1,0]),
        ([2,-3,5], [-1,0,4]),
        ([2,3,4], [4,6,8]),  # parallel, including the zero cross product
        ([0,0,0], [1,2,3]),
        *[([Fraction(rng.randrange(-6, 7), rng.randrange(1, 7)) for _ in range(3)],
           [Fraction(rng.randrange(-6, 7), rng.randrange(1, 7)) for _ in range(3)])
          for _ in range(12)],
    ]:
        x,y,z = a
        u,v,w = b
        # Independent formula, with the middle coordinate's sign explicit.
        product = [y*w-z*v, -(x*w-z*u), x*v-y*u]
        assert sum(x*y for x, y in zip(product, a, strict=True)) == 0
        assert sum(x*y for x, y in zip(product, b, strict=True)) == 0
        wrong = product.copy()
        wrong[1] += 1
        for grade, form in ((tuple_grade, render_tuple),
                            (matrix_grade, lambda xs: render([xs])),
                            (matrix_grade, lambda xs: render([[x] for x in xs]))):
            expr = f"cross({form(a)},{form(b)})"
            reversed_expr = f"cross({form(b)},{form(a)})"
            expected = form(product)
            assert grade.verify(expected, expr).equivalent is True
            assert grade.prepare(expr).compare(grade.prepare(expected)).equivalent is True
            assert auto.verify(expected, expr).equivalent is True
            assert grade.verify(form(wrong), expr).equivalent is False
            assert auto.verify(form(wrong), expr).equivalent is None
            assert grade.verify(form([-x for x in product]), reversed_expr).equivalent is True
    assert tuple_grade.verify("(0,0,4)", "cross((sqrt(2),0,0),(0,sqrt(8),0))").equivalent is True


def test_vector_operations_evaluate_complete_matrix_expressions():
    v = Verifier()
    a = render([[1, 2], [3, 4]])
    col = render([[5], [6]])
    row = render([[7, 8]])
    assert v.verify("431", f"dot({a}*{col},{row})").equivalent is True
    assert v.verify("431", f"dot(({a}*{col})^T,{row}^T)").equivalent is True
    assert v.verify("1810", f"squared_norm({a}*{col})").equivalent is True
    assert v.verify("226", f"dot({row},{row}+{row})").equivalent is True

    matrix_grade = Verifier(answer_type="matrix")
    ex, ey = render([[1],[0],[0]]), render([[0],[1],[0]])
    ez = render([[0],[0],[1]])
    expr = f"cross({ex}+{ex},{ey})"
    assert matrix_grade.verify(render([[0],[0],[2]]), expr).equivalent is True
    assert matrix_grade.verify(ez, f"cross({ex},{ey})").equivalent is True
    assert matrix_grade.verify(ez, f"cross({ey},{ex})").equivalent is False
    assert matrix_grade.verify(ez + "^T", f"cross({ex},{ey})").equivalent is False
    assert matrix_grade.verify(ez + "^T", f"cross({ex}^T,{ey}^T)").equivalent is True
    assert matrix_grade.verify(ez, f"cross({ex}^T,{ey})").equivalent is None
    assert matrix_grade.verify(ez, f"cross((1,0,0),{ey})").equivalent is None
    assert matrix_grade.verify(render([[1]]), f"dot({ex},{ey})").equivalent is None
    assert matrix_grade.verify(ez, "cross((1,0,0),(0,1,0))").equivalent is None
    assert Verifier(answer_type="tuple").verify("(0,0,1)", f"cross({ex},{ey})").equivalent is None


def test_vector_operations_reject_malformed_or_ambiguous_surface():
    v = Verifier()
    square = render([[1, 2], [3, 4]])
    row = render([[1, 2]])
    for expr in [
        "dot((1,2),(3,4))+1",
        "dot((1,2),(3,4)) 2",
        "dotter((1,2),(3,4))",
        "dot((1,2),(3,4),(5,6))",
        "dot((1,2),(3,4))cm",
        "dot((1,2),3,4)",
        "dot((1,2))",
        "dot(1,2)",
        "dot((1,2),(3))",
        "dot((1,2),(3,4,5))",
        "dot((1,234),(1,1))",
        "dot((1, 002),(1,1))",
        "dot((1,234.5),(1,1))",
        "dot((1,2),(3,4))=11",
        "dot((1,2),(x,4))",
        "dot((1,2),(sqrt(-1),4))",
        "dot((1,2),(1/0,4))",
        "dot((0,0),((1/0)^0,1))",
        "dot((0,0),(x-x,1))",
        "dot((1,1),(0*sqrt(-1),2))",
        "norm((3))",
        "norm(())",
        "norm((1,2),(3,4))",
        "norm((1 cm,2 cm))",
        r"norm\left((3,4))",
        r"norm((3,4)\right)",
        "norm((pi,1))",
        f"norm({square})",
        f"dot({square},{row})",
        f"dot({row},{square})",
        f"norm(({row})^2)",
        "cross((1,2),(3,4))",
        "cross((1,2,3,4),(4,3,2,1))",
        "cross((1,2,3),(3,4,5)) trailing",
    ]:
        assert v.verify("0", expr).equivalent is None, expr
    # Explicit vector operations do not establish tuple semantics for a
    # separate bare pair, nor does a matching scalar supply missing entries.
    assert v.verify("(3,4)", "(3,4)").equivalent is None
    assert v.verify("235", "dot((1, 234),(1, 1))").equivalent is True
    assert v.verify("(0,0,1)", "cross((1,0,0),(0,1,0))").equivalent is True
    assert Verifier(answer_type="tuple").verify("(11,)", "dot((1,2),(3,4))").equivalent is None
    assert Verifier(answer_type="tuple").verify("(3,4)", "norm((3,4))").equivalent is None

    # A mismatching automatic structured value can itself produce review,
    # so assert rejection under an explicitly typed tuple rubric as well.
    tuple_grade = Verifier(answer_type="tuple")
    key = "(0,0,1)"
    valid = "cross((1,0,0),(0,1,0))"
    for expr in [
        valid + "+1",
        valid + "(1,2,3)",
        valid + " cm",
        valid + "= (0,0,1)",
        "cross((1,0,0),(0,1,0),(1,1,1))",
        "cross((1,0,0),(0,1))",
        "cross((1,000,2),(0,1,0))",
        "cross((1,0,0),(0,sqrt(-1),0))",
        "cross((1,0,0),(0,z,0))",
        "crosses((1,0,0),(0,1,0))",
        "cross((1,0,0),(0,1,0]",
    ]:
        actual = tuple_grade.verify(key, expr)
        expected = tuple_grade.verify(expr, key)
        assert actual.equivalent is None and actual.side == "actual", expr
        assert expected.equivalent is None and expected.side == "expected", expr


def test_vector_operations_resource_limits_and_completion_extraction():
    v = Verifier()
    full = render_tuple([1]*64)
    half = render_tuple([1]*32)
    assert v.verify("8", f"norm({full})").equivalent is True
    assert v.verify("32", f"dot({half},{half})").equivalent is True
    unit = "dot((1,),(2,))"
    assert Verifier(tokens=12).verify("2", unit).equivalent is True
    assert Verifier(depth=2).verify("1", "norm((1,))").equivalent is True
    for opts, expr in [
        ({}, f"norm({render_tuple([1]*65)})"),
        ({}, f"dot({half},{render_tuple([1]*33)})"),
        ({}, f"dot({half},{render([[1]*33])})"),
        ({}, f"norm({render([[1]]*9)}*{render([[1]*9])})"),
        ({"tokens": 11}, unit),
        ({"depth": 1}, "norm((1,))"),
        ({"depth": 1}, f"norm({render([[1]])})"),
        ({"bits": 8}, "dot((127,),(127,))"),
        ({"degree": 2}, "squared_norm((pi^2,0))"),
        ({"work": 100}, f"norm({full})"),
        ({}, "norm((65536,))"),  # the existing radicand-size ceiling
    ]:
        result = Verifier(**opts).verify("1", expr)
        assert (result.status, result.side) == ("resource_limit_exceeded", "actual"), (opts, expr, result)

    complete = Verifier(completion=True)
    box = r"\boxed{dot((1,2),(3,4))}"
    for prefix in ("", "The dot product is ", "The dot product is: ", "Final answer: "):
        assert complete.verify("11", prefix+box).equivalent is True, prefix
    for prefix in ("The cross product is ", "The dot product would be ", "Part (b): ",
                   "The earlier dot product is 0.\nFinal answer: ", "If the angle is zero, ",
                   "No final answer.\nThe dot product is "):
        assert complete.verify("11", prefix+box).equivalent is None, prefix
    assert complete.verify("11", box+"+1").equivalent is None
    assert complete.prepare("11").verify("Final answer: "+box).equivalent is True
    cross = r"\boxed{cross((1,0,0),(0,1,0))}"
    assert complete.verify("(0,0,1)", "The cross product is "+cross).equivalent is True
    assert complete.verify("(0,0,1)", "The dot product is "+cross).equivalent is None
    assert Verifier(completion=True, answer_type="tuple").verify(
        "(0,0,1)", "Final answer: "+cross).equivalent is True
    malformed = "Final answer: " + r"\boxed{dot((−1,2),(3,4])}"
    result = complete.verify("1", malformed)
    assert result.equivalent is None and result.side == "actual"
    assert result.offset == malformed.encode().index(b"]")
