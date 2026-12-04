"""Measure exact complex scalar grading and audit a fixed development sample."""
import argparse
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import islice
import json
from pathlib import Path
import platform
import random
import re
import subprocess
import sys

from trig import comparator, worker


def corpus():
    import sympy as sp

    rng = random.Random(1740)

    def tex(z):
        return sp.latex(sp.Rational(z.x) + sp.I*sp.Rational(z.y))

    rows = []
    for block in range(3):
        for op in ("sum", "difference", "product", "quotient", "conjugate", "power", "root", "modulus"):
            a, b, c, d = ((7*block + rng.randrange(1, 8)) * rng.choice((-1, 1)) for _ in range(4))
            z, w = sp.QQ_I(a, b), sp.QQ_I(c, d)
            x, y = rf"\left({tex(z)}\right)", rf"\left({tex(w)}\right)"
            if op == "sum":
                expr, truth = x+"+"+y, z+w
            elif op == "difference":
                expr, truth = x+"-"+y, z-w
            elif op == "product":
                expr, truth = x+y, z*w
            elif op == "quotient":
                expr, truth = rf"\frac{{{x}}}{{{y}}}", z/w
            elif op == "conjugate":
                expr, truth = rf"\overline{{{tex(z)}}}", sp.QQ_I(a, -b)
            elif op == "power":
                expr, truth = x+"^{-3}", z**-3
            elif op == "root":
                expr, truth = rf"\sqrt{{{tex(z**2)}}}", z if a > 0 else -z
            else:
                # Integer triples give an exact rational modulus.
                z = sp.QQ_I(a*a-b*b, 2*a*b)
                expr, truth = rf"\left|{tex(z)}\right|", sp.QQ_I(a*a+b*b)
            for delta in (sp.QQ_I.zero, sp.QQ_I(0, sp.QQ(1, 7))):
                rows.append((expr, tex(truth+delta), not bool(delta)))
    rng.shuffle(rows)
    assert len(rows) == len(set(rows)) == 48
    return rows


def prompt_answers():
    import sympy as s
    i = s.I
    x = s.symbols("x")
    det = s.Matrix([[-4, 2, -4+3*i], [3, -5, 2-5*i], [-4+3*i, 2-5*i, x]]).det()
    return {668: s.conjugate((2-i)/(1+i)), 681: i**2022/(2-i),
            904: -1+2*i, 1740: 2-2*i, 2065: s.conjugate((1+2*i)/i**3),
            2923: (2+i)*(1-3*i), 3062: s.solve(det, x)[0], 3583: (1+2*i)/(1-i),
            3839: sum(s.binomial(8, k)*i**(k-1) for k in range(1, 9))}


def final_box(text):
    """Extract the unique balanced box for the independent audit of these short answers."""
    if text.startswith("<think>"):
        if text.count("<think>") != 1 or text.count("</think>") != 1:
            raise ValueError("expected a single closed reasoning block")
        text = text.partition("</think>")[2]
    if text.count(r"\boxed{") != 1:
        raise ValueError("expected one box in reviewed submission")
    tail = text.split(r"\boxed{")[1]
    depth = 1
    for j, char in enumerate(tail):
        depth += (char == "{") - (char == "}")
        if depth == 0:
            return tail[:j]
    raise ValueError("unclosed box")


def replay(shard):
    import sympy as sp
    from sympy.parsing.latex import parse_latex
    from openr1_full import source
    from verimath import Verifier

    manifest = json.loads(Path(__file__).with_name("openr1-v010-shards.json").read_bytes())
    with shard.open("rb") as f:
        digest = file_digest(f, "sha256").hexdigest()
    if digest != manifest["shards"][0]["sha256"]:
        raise ValueError("expected pinned development shard zero")
    prompt_keys = prompt_answers()
    grader = Verifier(completion=True, answer_type="complex")
    default = Verifier(completion=True)
    screened, results = [], []
    for index, row in enumerate(islice(source(shard, ["answer", "generations"]), 4096)):
        key = row["answer"]
        if re.search(r"(?<![a-zA-Z])i(?![a-zA-Z])", key):
            screened.append(index)
        if index not in prompt_keys:
            continue
        for generation, response in enumerate(row["generations"]):
            result = grader.verify(key, response)
            # A separate TeX parser, explicit imaginary unit and independently
            # solved prompt also check submissions with an unusable source key.
            box = final_box(response)
            parsed = parse_latex(box.replace(r"\dfrac", r"\frac").replace(r"\tfrac", r"\frac"), backend="lark")
            exact = parsed.subs(sp.Symbol("i"), sp.I)
            assert not exact.free_symbols
            agrees = sp.expand_complex(exact-prompt_keys[index]).simplify() == 0
            if result.equivalent is not None and result.equivalent != agrees:
                raise ValueError(f"prompt disagreement at {index}/{generation}")
            results.append(dict(row=index, generation=generation, status=result.status, side=result.side,
                                default_status=default.verify(key, response).status, prompt_agreement=agrees))
    assert set(prompt_keys) <= set(screened) and len(results) == 18
    return dict(revision=manifest["revision"], shard_sha256=digest, screened_rows=screened, results=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", choices=("verimath", "math-verify", "math-verify-declared"))
    parser.add_argument("--output", type=Path)
    parser.add_argument("--shard", type=Path)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("rounds must be positive")
    if args.worker:
        grade = None
        if args.worker == "verimath":
            from verimath import Verifier
            v = Verifier(answer_type="complex", workers=1, cache_size=0)
            def grade(a, b):
                return v.verify(a, b).equivalent
        engine = args.worker
        if engine == "math-verify-declared":
            engine = "math-verify"
            compare = comparator(engine)
            # The upstream TeX converter recognizes uppercase I as SymPy's
            # imaginary unit. Translate only standalone i in this authored corpus.
            unit = re.compile(r"(?<![a-zA-Z\\])i(?![a-zA-Z])")
            def grade(a, b):
                return compare(unit.sub("I", a), unit.sub("I", b))
        print(json.dumps(worker(engine, json.load(sys.stdin), args.rounds, grade)))
        return
    if not args.output:
        parser.error("provide --output")
    from verimath import _native
    rows = corpus()
    data = json.dumps(rows).encode()
    report = dict(rows=len(rows), equal=sum(t for _, _, t in rows), rounds=args.rounds,
                  corpus_sha256=sha256(data).hexdigest(), native_sha256=sha256(Path(_native.__file__).read_bytes()).hexdigest(),
                  platform=platform.platform(), cpu=platform.processor(), python=platform.python_version(),
                  dependencies={p: version(p) for p in ("sympy", "lark", "latex2sympy2-extended", "psutil")}, runs={})
    for name in ("verimath", "math-verify", "math-verify-declared"):
        raw = subprocess.check_output([sys.executable, __file__, "--worker", name, "--rounds", str(args.rounds)],
                                      input=data, timeout=180)
        report["runs"][name] = json.loads(raw)
    if report["runs"]["verimath"]["outcomes"] != {"correct": len(rows)}:
        raise ValueError(report["runs"]["verimath"]["outcomes"])
    if args.shard:
        report["development_sample"] = replay(args.shard)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
