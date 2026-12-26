"""Generate a seeded exact oracle and compare all public verdict fields between builds.

No local datasets or project fixture data are needed. CPython's Fraction, integer
arithmetic and exact membership tests provide the independent mathematical oracle.
"""

from __future__ import annotations

import argparse
import json
import operator
import platform
import subprocess
import sys
from collections import Counter, defaultdict
from collections.abc import Callable, Iterator
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from fractions import Fraction as F
from hashlib import sha256
from itertools import zip_longest
from math import comb, factorial, isqrt
from pathlib import Path
from random import Random

sys.dont_write_bytecode = True


@dataclass
class Case:
    group: str
    key: str
    answer: str
    want: bool | str | None
    config: tuple = ()
    # None as want means mathematical abstention is required. "record" means
    # the input has no independent grading oracle; all fields are still compared.
    action: str = "verify"
    membership: Callable[[F], tuple[bool, bool]] | None = None


class Generator:
    def __init__(self, seed: int, divisor: int):
        self.rng = Random(seed)
        self.divisor = divisor

    def n(self, count):
        return max(count // self.divisor, 1)

    def ratio(self, bits=8):
        return F(
            self.rng.getrandbits(bits) * self.rng.choice((-1, 1)),
            self.rng.getrandbits(bits) or 1,
        )

    def nonzero(self, bits=8):
        return self.ratio(bits) or F(1)

    def equivalent_and_wrong(self, group, expected, answer, wrong, *, config=(), action="verify"):
        yield Case(group, expected, answer, True, config, action)
        yield Case(group, wrong, answer, False, config, action)

    def arithmetic(self):
        operations = {"+": operator.add, "-": operator.sub, "*": operator.mul, "/": operator.truediv}
        bounds = [0, 1, 2, 31, 32, 33, 62, 63, 64, 65, 127, 128, 129, 191, 255, 256]
        edge = [0, 1, -1] + [
            sgn * (2**bit + delta) for bit in bounds[3:] for delta in (-1, 0, 1) for sgn in (-1, 1)
        ]
        for i in range(self.n(9000)):
            if i % 7 == 0:
                a = F(self.rng.choice(edge), abs(self.rng.choice(edge)) or 1)
                c = F(self.rng.choice(edge), abs(self.rng.choice(edge)) or 1)
            elif i % 7 == 1:
                bits = self.rng.choice(bounds)
                a = self.ratio(max(bits, 1))
                c = self.ratio(max(bits, 1))
            elif i % 7 in (2, 3):
                a, c = self.ratio(63), self.ratio(64)
            elif i % 7 == 4:
                a, c = self.ratio(100), self.ratio(7)
            else:
                a, c = self.ratio(), self.ratio()
            op = self.rng.choice(tuple(operations))
            if op == "/" and c == 0:
                c = F(1)
            want = operations[op](a, c)
            form = f"({a}){op}({c})"
            # Always change the target by a small exact rational. No floating-point oracle.
            delta = F(1, 99991)
            yield from self.equivalent_and_wrong("arithmetic", str(want), form, str(want + delta))
        for _ in range(self.n(1300)):
            factor = self.rng.choice(edge[3:])
            a = self.nonzero(8)
            # The initial product may promote, and the quotient must reduce exactly.
            expr = f"(({a})*({factor}))/({factor})"
            yield from self.equivalent_and_wrong("promotion_roundtrip", str(a), expr, str(a + 1))
            expr = f"(({factor})-({factor}))+({a})"
            yield Case("promotion_roundtrip", str(a), expr, True)
            expr = f"({factor})/({-factor})"
            yield Case("promotion_roundtrip", "-1", expr, True)

    def decimal(self):
        for i in range(self.n(1500)):
            places = self.rng.choice((1, 2, 8, 9, 18, 19, 20, 32, 38, 60, 100, 200))
            scale = 10**places
            n = self.rng.randrange(0, scale * 10)
            sign = self.rng.choice((-1, 1))
            integer, fractional = divmod(n, scale)
            expr = (
                ("-" if sign < 0 else "")
                + f"{integer}.{fractional:0{places}d}"
                + "0" * self.rng.randrange(0, 4)
            )
            exact = F(sign * n, scale)
            yield from self.equivalent_and_wrong("decimal", str(exact), expr, str(exact + F(1, scale)))
            if i % 11 == 0:
                # A spelling that has a small reduced fraction but a long significand.
                yield Case("decimal", str(exact), f"({expr})*1", True)

    def powers_and_radicals(self):
        for i in range(self.n(900)):
            base = self.nonzero(self.rng.choice((5, 10, 24, 63)))
            power = self.rng.randrange(0, 8) * self.rng.choice((-1, 1))
            exact = base**power
            yield from self.equivalent_and_wrong(
                "power", str(exact), f"({base})^({power})", str(exact + 1)
            )
            k = self.rng.randrange(1, 1000)
            r = self.rng.choice((2, 3, 5, 7, 11, 13))
            yield Case("radical", f"{k}*sqrt({r})", f"sqrt({k * k * r})", True)
            yield Case("radical", f"{k + 1}*sqrt({r})", f"sqrt({k * k * r})", False)
        for i in range(self.n(200)):
            r = self.rng.choice((2, 3, 5, 7, 11, 13))
            coefficient = self.rng.randint(1, 8)
            places = self.rng.choice((3, 12, 18, 38, 80))
            scale = 10**places
            floor = isqrt(r * coefficient**2 * scale**2)
            for numerator in (floor, floor + 1):
                upper = F(numerator, scale)
                within = coefficient**2 * r * upper.denominator**2 <= upper.numerator**2
                yield Case(
                    "certified_tolerance",
                    str(upper - 1),
                    f"{coefficient}*sqrt({r})",
                    within,
                    (("abs_tol", "1"),),
                )

    def polynomial(self):
        poly_config = (("variable", "x"),)
        for i in range(self.n(1400)):
            a, b = self.ratio(self.rng.choice((5, 10, 31))), self.ratio(self.rng.choice((5, 10, 31)))
            n = self.rng.randrange(1, 6)
            coefficients = [F(comb(n, k)) * a**k * b ** (n - k) for k in range(n + 1)]
            expanded = "+".join(f"({c})*x^{j}" for j, c in enumerate(coefficients))
            source = f"(({a})*x+({b}))^{n}"
            yield from self.equivalent_and_wrong(
                "polynomial", source, expanded, f"({source})+1", config=poly_config
            )
            if i % 3 == 0:
                derivative = "+".join(f"({j * c})*x^{j - 1}" for j, c in enumerate(coefficients) if j)
                expr = f"diff({source},x)"
                yield from self.equivalent_and_wrong(
                    "calculus", derivative, expr, f"({derivative})+1", config=poly_config
                )
                lo, hi = -2, 3
                integral = sum(
                    c * F(hi ** (j + 1) - lo ** (j + 1), j + 1) for j, c in enumerate(coefficients)
                )
                yield from self.equivalent_and_wrong(
                    "calculus",
                    str(integral),
                    f"integrate({source},x,{lo},{hi})",
                    str(integral + 1),
                    config=poly_config,
                )
        multi = (("variables", "x,y"),)
        for _ in range(self.n(1100)):
            a, b = self.ratio(12), self.ratio(20)
            c = self.ratio(17)
            source = f"(({a})*x+({b})*y+({c}))^2"
            expanded = "+".join(
                f"({q})*{term}"
                for q, term in (
                    (a * a, "x^2"),
                    (b * b, "y^2"),
                    (c * c, "1"),
                    (2 * a * b, "x*y"),
                    (2 * a * c, "x"),
                    (2 * b * c, "y"),
                )
            )
            yield from self.equivalent_and_wrong(
                "multivariate", source, expanded, f"{source}+1", config=multi
            )

    def rational_functions(self):
        config = (("answer_type", "rational_function"),)
        for i in range(self.n(1300)):
            r = self.ratio(self.rng.choice((4, 15, 31)))
            s = self.ratio(self.rng.choice((4, 15, 31)))
            a = f"x-({r})"
            b = f"x-({s})"
            # The real domains retain a hole at each distinct root, independent of multiplicity.
            base = f"(({a})*({b}))/(({a})*({b}))"
            repeat = f"(({a})^2*({b})^2)/(({a})^2*({b})^2)"
            yield Case("rational_function", base, repeat, True, config)
            yield Case("rational_function", base, "1", False, config)
            yield Case("rational_function", base, f"({repeat})+1", False, config)
            if i % 3 == 0:
                yield Case("rational_function", base, f"({a})/({a})", r == s, config)
                yield Case("rational_function", "0", f"0/({a})", False, config)
        for key, ans, want in [
            ("1/(1/x)", "x", False),
            ("(x/x)^0", "1", False),
            ("1/x+1/(x+1)", "(2*x+1)/(x^2+x)", True),
            ("(x^4+1)/(x^4+1)", "1", True),
            ("1", "1/(x-x)", None),
        ]:
            yield Case(
                "rational_function", key, ans, want, config, "prepared" if want is not None else "verify"
            )

    def relations(self):
        config = (("variable", "t"),)
        for _ in range(self.n(1550)):
            lo, hi = sorted((self.ratio(12), self.ratio(12)))
            if lo == hi:
                hi += 1
            scale = self.rng.randint(1, 10**6)
            ref_closed = self.rng.choice((True, False))
            actual_closed = self.rng.choice((True, False))
            key = f"({lo})<t{'<=' if ref_closed else '<'}({hi})"
            actual = f"({hi * scale}){'>=' if actual_closed else '>'}{scale}*t>({lo * scale})"

            def membership(point, a=lo, b=hi, rc=ref_closed, ac=actual_closed):
                return (
                    a < point and (point < b or (rc and point == b)),
                    a < point and (point < b or (ac and point == b)),
                )

            yield Case(
                "relation", key, actual, ref_closed == actual_closed, config, "inspect", membership
            )
            # Translated quadratic has exact rational roots, whose endpoint inclusion is independent.
            midpoint, width = (lo + hi) / 2, (hi - lo) / 2
            expr = f"(t-({midpoint}))^2{'<=' if actual_closed else '<'}({width**2})"
            second_key = f"({lo}){'<=' if ref_closed else '<'}t{'<=' if ref_closed else '<'}({hi})"

            def quad_membership(point, a=lo, b=hi, rc=ref_closed, ac=actual_closed):
                return (
                    a < point < b or (rc and point in (a, b)),
                    a < point < b or (ac and point in (a, b)),
                )

            yield Case(
                "relation_quadratic",
                second_key,
                expr,
                ref_closed == actual_closed,
                config,
                "inspect",
                quad_membership,
            )

    def structures(self):
        for i in range(self.n(1000)):
            values = [self.ratio(20) for _ in range(5)]
            set_form = lambda x: "{" + ",".join(map(str, x)) + "}"
            config = (("answer_type", "set"),)
            yield Case("set", set_form(values), set_form(values[::-1] + values[:2]), True, config)
            yield Case(
                "set", set_form(values), set_form(values[:-1]), set(values) == set(values[:-1]), config
            )
            config = (("answer_type", "tuple"),)
            render = lambda x: "(" + ",".join(map(str, x)) + ")"
            yield Case("tuple", render(values), render(values[::-1]), values == values[::-1], config)
            if i % 2 == 0:
                config = (("answer_type", "matrix"),)
                n, m, k = (self.rng.randrange(1, 4) for _ in range(3))
                a = [[self.ratio(9) for _ in range(m)] for _ in range(n)]
                b = [[self.ratio(11) for _ in range(k)] for _ in range(m)]
                product = [
                    [sum(x * y for x, y in zip(row, col, strict=True)) for col in zip(*b)] for row in a
                ]
                render = lambda x: (
                    r"\begin{pmatrix}"
                    + r"\\".join("&".join(map(str, row)) for row in x)
                    + r"\end{pmatrix}"
                )
                expr = f"{render(a)}*{render(b)}"
                yield Case("matrix", render(product), expr, True, config)
                product[-1][-1] += 1
                yield Case("matrix", render(product), expr, False, config)

    def assignments_and_counts(self):
        for _ in range(self.n(900)):
            a, b, c, d, u, v = [self.rng.randrange(-10000, 10000) for _ in range(6)]
            det = a * d - b * c
            system = (
                r"\begin{cases}" + f"{a}*x+({b})*y={u}" + r"\\" + f"{c}*x+({d})*y={v}" + r"\end{cases}"
            )
            config = (("assignments", "x,y"),)
            if det != 0:
                x, y = F(d * u - b * v, det), F(a * v - c * u, det)
                yield Case("assignments", system, f"(y,x)=({y},{x})", True, config)
                yield Case("assignments", system, f"x={x},y={y + 1}", False, config)
            else:
                yield Case("assignments", system, "(x,y)=(0,0)", None, config)
            n = self.rng.randrange(0, 45)
            k = self.rng.randrange(0, n + 1)
            cfg = (("answer_type", "count"),)
            for key, expr in ((factorial(n), f"{n}!"), (comb(n, k), rf"\binom{{{n}}}{{{k}}}")):
                yield from self.equivalent_and_wrong("count", str(key), expr, str(key + 1), config=cfg)

    def parsing_and_limits(self):
        for i in range(self.n(1200)):
            q = self.nonzero(self.rng.choice((6, 20, 64, 100)))
            for other in [
                f"{q}/0",
                f"({q}",
                f"{q}+☃",
                f"sqrt(-({abs(q)}))",
                f"({q})^1.25",
                f"({q})/({q}-{q})",
                rf"\frac{{{q}}}{{",
                f"{q}🤖",
            ][: 4 if i % 2 else 8]:
                # Grammar and treatment of unsupported operations belong to the differential rule.
                yield Case("malformed", str(q), other, "record")
            conf = (("completion", True),)
            yield Case("completion", str(q), rf"解答. Final answer: \boxed{{{q}}}", True, conf)
            yield Case("completion", str(q), rf"解答. Final answer: \boxed{{{q}+☃}}", "record", conf)
            yield Case(
                "completion",
                str(q),
                rf"First answer: \boxed{{{q + 1}}}. Final answer: \boxed{{{q}}}",
                None,
                conf,
            )
            bits = self.rng.choice((4, 7, 8, 31, 32, 63, 64, 65, 127, 128, 129, 256))
            k = 2**bits
            config = (("bits", bits),)
            yield Case("bit_bound", "1", str(k), "resource_limit_exceeded", config)
            yield Case("bit_bound", "1", f"({k - 1})+1", "resource_limit_exceeded", config)
            # The final answer fits, but literal parsing/operation order can breach a bound first.
            yield Case(
                "bit_bound", "1", f"(({k - 1})*({k - 1}))/(({k - 1})*({k - 1}))", "record", config
            )
            yield Case("bit_bound", "1", f"({k - 1})/({k - 1})", True, config)
            yield Case(
                "other_limits",
                "1",
                f"({q})+({q})-({q})",
                "record",
                ((self.rng.choice(("work", "depth", "tokens", "input_bytes")), 3),),
            )
        for key, candidate, conf, status in [
            ("1", "1", (("timeout_ms", 0),), "timeout"),
            ("1", "\ud800", (), "parse_failure"),
            ("\ud800", "1", (), "parse_failure"),
            ("sin(2)", "\ud800", (("input_bytes", 12),), "unsupported_expression"),
            ("1", "1" * 8193, (("input_bytes", 8192),), "resource_limit_exceeded"),
            ("x^5", "x^5", (("degree", 4),), "resource_limit_exceeded"),
            ("sin(2)", "1" * 13, (("input_bytes", 12),), "unsupported_expression"),
            ("1", "1/0", (), "inconclusive"),
            ("0", "0*(1/0)", (), "inconclusive"),
            ("1", "(1/0)^0", (), "inconclusive"),
        ]:
            yield Case("other_limits", key, candidate, status, conf)

    def all_cases(self) -> Iterator[Case]:
        for generate in (
            self.arithmetic,
            self.decimal,
            self.powers_and_radicals,
            self.polynomial,
            self.rational_functions,
            self.relations,
            self.structures,
            self.assignments_and_counts,
            self.parsing_and_limits,
        ):
            yield from generate()


def canonical(obj):
    return json.dumps(obj, ensure_ascii=True, separators=(",", ":"), sort_keys=True).encode("ascii")


def observed(result, explain=False):
    fields = {
        "status": result.status,
        "equivalent": result.equivalent,
        "message": result.message,
        "side": result.side,
        "offset": result.offset,
        "witness": result.witness,
    }
    if explain:
        fields["explain"] = result.explain()
    return fields


def check_case(verifier, case, index):
    witness = None
    if case.action == "prepared":
        left, right = verifier.prepare(case.key), verifier.prepare(case.answer)
        result = left.compare(right)
        assert observed(result) == observed(verifier.verify(case.key, case.answer))
    elif case.action == "inspect":
        result, point = verifier.inspect(case.key, case.answer)
        if point:
            witness = [point.variable, point.value, point.in_expected, point.in_actual]
            if case.membership is not None:
                expected = case.membership(F(point.value))
                assert expected == (point.in_expected, point.in_actual), (
                    index,
                    case.key,
                    case.answer,
                    witness,
                )
                assert expected[0] != expected[1] and point.variable == "t", (
                    index,
                    case.key,
                    case.answer,
                    witness,
                )
    else:
        result = verifier.verify(case.key, case.answer)
    payload = observed(
        result,
        explain=index % 23 == 0 and not any(0xD800 <= ord(c) <= 0xDFFF for c in case.key + case.answer),
    )
    if witness is not None:
        payload["membership_witness"] = witness
    if case.want == "record":
        truth = True
    elif isinstance(case.want, str):
        truth = result.status == case.want
    else:
        truth = result.equivalent is case.want
    return payload, truth


def batch_controls(verimath, generator_cases):
    pairs = [
        (c.key, c.answer)
        for c in generator_cases
        if not c.config and c.action == "verify" and c.want in (True, False)
    ][:512]
    assert pairs
    v = verimath.Verifier(cache_size=32, workers=2, timeout_ms=5000)
    expected = [observed(v.verify(*pair)) for pair in pairs]
    grouped = [observed(r) for r in v.verify_batch(pairs)]
    streamed = [observed(r) for r in verimath.verify_iter(iter(pairs), verifier=v, batch_size=128)]
    assert expected == grouped == streamed
    prepared = v.prepare("1/7")
    prepared_two = v.prepare_any(["1/7", "1/8"])
    checks = ["1/7", "2/14", "1/8", "1/0", "1/6"] * 32
    serial = [observed(prepared.verify(arg)) for arg in checks]
    serial_any = [(i, observed(r)) for i, r in (prepared_two.verify(x) for x in checks)]
    with ThreadPoolExecutor(max_workers=4) as pool:
        parallel = [observed(r) for r in pool.map(prepared.verify, checks)]
    assert serial == parallel
    return {"batch": grouped, "stream": streamed, "parallel": parallel, "prepared_any": serial_any}


def trial(args):
    stage = args.stage.resolve()
    package = stage if stage.name == "verimath" else stage / "verimath"
    assert (package / "__init__.py").is_file(), package
    sys.path.insert(0, str(package.parent))
    import verimath
    from verimath import _native

    assert Path(_native.__file__).resolve().parent == package
    all_cases = list(Generator(args.seed, args.divisor).all_cases())
    engines = {}
    counts = defaultdict(Counter)
    digests = defaultdict(sha256)
    digest = sha256()
    failed = []
    for index, case in enumerate(all_cases):
        config = dict(case.config)
        if case.config not in engines:
            options = {"cache_size": 0, "workers": 1, "timeout_ms": 5000}
            options.update(config)
            engines[case.config] = verimath.Verifier(**options)
        payload, truth = check_case(engines[case.config], case, index)
        row = [index, case.group, case.key, case.answer, case.config, case.want, payload]
        entry = canonical(row) + b"\n"
        digest.update(entry)
        digests[case.group].update(entry)
        counts[case.group]["total"] += 1
        counts[case.group]["status:" + payload["status"]] += 1
        counts[case.group]["record_only" if case.want == "record" else "oracle"] += 1
        if not truth:
            counts[case.group]["oracle_disagreements"] += 1
            if len(failed) < 50:
                failed.append(row)
        if args.details:
            print(entry.decode("ascii").rstrip())
    batch = batch_controls(verimath, all_cases)
    batch_hash = sha256(canonical(batch)).hexdigest()
    if args.details:
        print(canonical(["batch", batch]).decode("ascii"))
        return
    out = {
        "seed": args.seed,
        "divisor": args.divisor,
        "cases": len(all_cases),
        "digest": digest.hexdigest(),
        "groups": {g: dict(counts[g], digest=digests[g].hexdigest()) for g in sorted(counts)},
        "batch_digest": batch_hash,
        "batch_cases": len(batch["batch"]),
        "stream_cases": len(batch["stream"]),
        "concurrent_cases": len(batch["parallel"]),
        "prepared_any_cases": len(batch["prepared_any"]),
        "native_sha256": sha256(Path(_native.__file__).read_bytes()).hexdigest(),
        "generator_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "python": platform.python_version(),
        "oracle_disagreements": sum(x["oracle_disagreements"] for x in counts.values()),
        "disagreements": failed,
    }
    print(canonical(out).decode("ascii"))


def options(args):
    return ["--seed", str(args.seed), "--divisor", str(args.divisor)]


def call_trial(stage, args, details=False):
    cmd = [sys.executable, "-B", __file__, "trial", "--stage", str(stage), *options(args)]
    if details:
        cmd.append("--details")
    return cmd


def compare(args):
    old = args.baseline.resolve()
    new = args.candidate.resolve()
    if args.expect:
        baseline = json.loads(args.expect.read_bytes())
        assert baseline["seed"] == args.seed and baseline["divisor"] == args.divisor
        assert baseline["generator_sha256"] == sha256(Path(__file__).read_bytes()).hexdigest()
        assert baseline["python"] == platform.python_version()
        package = old if old.name == "verimath" else old / "verimath"
        (native,) = sorted(list(package.glob("_native*.pyd")) + list(package.glob("_native*.so")))
        assert sha256(native.read_bytes()).hexdigest() == baseline["native_sha256"]
    else:
        baseline = json.loads(subprocess.check_output(call_trial(old, args)))
    candidate = json.loads(subprocess.check_output(call_trial(new, args)))
    same = (baseline["digest"], baseline["batch_digest"]) == (
        candidate["digest"],
        candidate["batch_digest"],
    )
    changes = Counter()
    examples = []
    if not same:
        # Regenerate both outputs only if the compact fingerprints disagree.
        with (
            subprocess.Popen(call_trial(old, args, True), stdout=subprocess.PIPE) as a,
            subprocess.Popen(call_trial(new, args, True), stdout=subprocess.PIPE) as b,
        ):
            for row_a, row_b in zip_longest(a.stdout, b.stdout):
                if row_a != row_b:
                    x, y = json.loads(row_a), json.loads(row_b)
                    changes[x[1] if isinstance(x[0], int) else "batch"] += 1
                    if len(examples) < 20:
                        examples.append([x, y])
            assert a.wait() == b.wait() == 0
    result = {
        "same": same,
        "baseline": baseline,
        "candidate": candidate,
        "changed_cases": sum(changes.values()),
        "changes": dict(changes),
        "examples": examples,
    }
    out = json.dumps(result, indent=2, ensure_ascii=True)
    if args.output:
        args.output.write_text(out + "\n", encoding="utf-8")
    print(
        "case digest",
        baseline["digest"],
        candidate["digest"],
        "batch digest",
        baseline["batch_digest"],
        candidate["batch_digest"],
        "equal",
        same,
        "cases",
        candidate["cases"],
        "oracle disagreements",
        baseline["oracle_disagreements"],
        candidate["oracle_disagreements"],
    )
    if changes:
        print(dict(changes))
        for pair in examples[:5]:
            print(json.dumps(pair, ensure_ascii=True))
    return 0 if same and candidate["oracle_disagreements"] == 0 else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="mode", required=True)
    for sub in ("trial", "compare"):
        p = commands.add_parser(sub)
        p.add_argument("--seed", type=int, default=20261226)
        p.add_argument("--divisor", type=int, default=1, help="1 is the full generated suite")
        if sub == "trial":
            p.add_argument("--stage", type=Path, required=True)
            p.add_argument("--details", action="store_true")
        else:
            p.add_argument("--baseline", type=Path, required=True)
            p.add_argument("--candidate", type=Path, required=True)
            p.add_argument("--expect", type=Path, help="Reuse a prior compact baseline trial")
            p.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.divisor < 1:
        parser.error("--divisor must be positive")
    if args.mode == "trial":
        trial(args)
        return 0
    return compare(args)


if __name__ == "__main__":
    raise SystemExit(main())
