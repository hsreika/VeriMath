"""Adversarial comparisons of extraction, budgets, diagnostics and literals."""

import gzip
import json
import sys
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import product
from pathlib import Path
from random import Random

from replay import ROOT, load, pack, payload, sample

SEED = 9182623


def cases(with_sample):
    nums = [
        "0",
        "00",
        "1",
        "2",
        "03",
        "0.0",
        "01.20",
        "1.00",
        "1.001",
        "0.000000001",
        ".5",
        "0.",
        "1.",
        ".",
        "..",
        "1.2.3",
        "1 2",
        "1/2",
        "1/0",
        "2e5",
        "2^5",
        "1_000",
        "2 cm",
        "3!",
        "2%",
        "2x",
        "a=2",
        "x=-2",
        "2π",
        "π",
        "١",
        "３",
        "0\x00",
        "1…",
        "-1",
        "+2",
        "",
        "9223372036854775807",
        "9223372036854775808",
        "18446744073709551615",
        "0.00000000000000001",
        "0.000000000000000001",
        "1.00000000000000000",
        "0" * 70 + "1.00",
        "9" * 20,
    ]
    for prefix, d in product(("", "-", "+", "−", "- ", "±"), nums):
        s = prefix + d
        for cfg in [
            {},
            {"completion": True},
            {"extraction": "final_line"},
            {"extraction": "gsm8k"},
            {"answer_type": "count"},
            {"abs_tol": "0.1"},
            {"unit": "cm"},
            {"variable": "y"},
        ]:
            yield "rubric", cfg, s, "1"
            yield "rubric", cfg, "1", s
        for before, after in [
            ("", ""),
            ("   ", "\n"),
            (r"\boxed{", "}"),
            ("前。\nFinal answer: $", "$"),
            ("a = ", ""),
            ("The value of a is \\boxed{", "}."),
        ]:
            x = before + s + after
            for comp in [False, True] if before in ("", "   ", r"\boxed{") else [True]:
                key = "a=1" if before.startswith(("a", "The")) else "1"
                opts = {"completion": comp}
                for work in range(len(x.encode()), len(x.encode()) + 13):
                    yield "work", dict(opts, work=work), key, x
                for t, depth in product(range(5), range(2)):
                    yield "syntax", dict(opts, tokens=t, depth=depth), key, x
                for b in (0, 1, 2, 3, 4, 5, 8, 12, 32, 63, 64):
                    yield "bits", dict(opts, bits=b), key, x
    rng = Random(SEED)
    configs = [
        ({}, "2"),
        ({"choices": "ABCD"}, "A"),
        ({"answer_type": "tuple"}, "(1,2)"),
        ({"answer_type": "interval"}, "(1,2)"),
        ({"answer_type": "rational_function"}, "(x-1)/(x-1)"),
        ({"answer_type": "matrix"}, r"\begin{pmatrix}1\end{pmatrix}"),
        ({"variables": "x,y"}, "x+y"),
        ({"assignments": "a,b"}, "a=1,b=2"),
        ({"answer_type": "complex"}, "i"),
        ({"answer_type": "set"}, r"\{1,2\}"),
    ]
    wrappers = [
        ("", ""),
        (" ", ""),
        ("$", "$"),
        ("$$", "$$"),
        (r"\[", r"\]"),
        (r"\(", r"\)"),
        ("$$", "$"),
        (r"\[", ""),
        ("", "$"),
        (r"\[", r".\]"),
        (r"\(", r".\)"),
        ("$", ".$"),
        ("", "."),
        ("  ", "  "),
    ]
    history = [
        "",
        " ",
        "\n",
        "\r\n",
        "\t",
        "\u2002",
        "\u200b",
        "\ufeff",
        r"\,",
        "Γ。",
        "Final answer: 3\n",
        "**Answer:** 4\n",
        "Answer:\n",
        "A.",
        "Final Answer: ",
        "Do NOT submit ",
        "My guess is ",
        "my choice was A\n",
        "correct B\n",
        "Select D.\n",
        "The answer is not ",
        "not ",
        "less than ",
        "approximately ",
        "Be careful!\n",
        "A = ",
        r"\boxed{3}",
        r"\boxed{A}",
        r"\frac{2}",
        r"\sqrt",
        "x=",
        "",
        "\n",
        "\n\n",
        "x",
        "0",
        "1!",
        "2.3",
        "2+",
        "3**",
        "✓",
        "好",
        chr(96) * 3 + "text\n",
        chr(96) * 3,
        "~",
        "<think>",
        "</think>",
        "<THINK>",
        "<think> A = 4 </think>",
        "<think>##\n<think>",
    ]
    for cfg, key in configs:
        for before, after in wrappers:
            for lead in history:
                yield (
                    "boxed",
                    dict(cfg, completion=True),
                    key,
                    lead + before + "\\boxed{" + key + "}" + after,
                )
    atoms = history + [
        "Final answer: ",
        "## AnsweR",
        "Therefore, ",
        " \naNSwer",
        "choosE",
        "the true ",
        "I chose",
        "Option: D",
        "final:",
        "the false ",
        "I pick",
        "the answer is",
        "is given by",
        "A answer",
        r"\[",
        r"\]",
        "$",
    ]
    for i in range(45000):
        cfg, key = rng.choice(configs)
        lead = "".join(rng.choices(atoms, k=rng.randrange(10)))
        before, after = rng.choice(wrappers)
        candidate = rng.choice(
            [
                key,
                key,
                key,
                "A",
                "1.5",
                "-2",
                "1/2",
                "\\boxed{" + key + "}",
                " ",
                "<think>",
                "1} + \\boxed{2",
                "x=3",
                "4/0",
                r"\sqrt{3}",
            ]
        )
        yield (
            "history",
            dict(cfg, completion=True),
            key,
            lead + before + "\\boxed{" + candidate + "}" + after,
        )
    if not with_sample:
        return
    for c, k, x in sample():
        yield "development_sample", {"choices": c, "completion": True}, k, x


def check_front(stage, with_sample):
    Verifier, *_ = load(stage)
    baseline = ROOT / "builds" / "old" / "front.jsonl.gz"
    old = stage == "old"
    out = ROOT / "builds" / stage
    cache = {}
    digest = sha256()
    counts = Counter()
    delta = Counter()
    verdicts = Counter()
    with (
        gzip.open(baseline, "wb" if old else "rb", compresslevel=1) as saved,
        (out / "front.diff.jsonl").open("wb") as f,
    ):
        for i, (kind, cfg, k, x) in enumerate(cases(with_sample)):
            c = tuple(cfg.items())
            if c not in cache:
                cache[c] = Verifier(**cfg, workers=1)
            r = payload(cache[c].verify(k, x))
            row = pack([kind, r])
            counts[kind] += 1
            digest.update(row)
            verdicts[r[0]] += 1
            if old:
                saved.write(row)
            else:
                prior = saved.readline()
                if row != prior:
                    delta[kind] += 1
                    if delta[kind] <= 100 and kind != "development_sample":
                        f.write(pack([i, kind, cfg, k, x, json.loads(prior), r]))
        if not old:
            assert not saved.readline()
    summary = {
        "seed": SEED,
        "counts": counts,
        "n": sum(counts.values()),
        "statuses": verdicts,
        "changes": delta,
        "digest": digest.hexdigest(),
    }
    (out / "front.json").write_text(json.dumps(summary, indent=2))
    print(summary, flush=True)
    assert not delta
    assert not set(verdicts) & {"internal_execution_failure", "timeout", "cancelled"}


def generate():
    terms = [
        "0",
        "1",
        "09",
        "2",
        "0000",
        "1234567890123456789",
        "1844674407370955161",
        "18446744073709551615",
        "2.",
        "0.2",
        "-2",
        "+.4",
        "1+2",
        "",
        " 1",
        "x",
        "١",
        "3_5",
    ]
    for n, d, typ in product(terms, terms, ("/", "frac", "dfrac", "tfrac")):
        s = n + "/" + d if typ == "/" else "\\" + typ + "{" + n + "}{" + d + "}"
        for left, right, comp in [
            ("", "", False),
            ("  $", "$", False),
            ("β\n\\boxed{", "}", True),
            ("The value of a is \\boxed{", "}.", True),
        ]:
            x = left + s + right
            yield {}, x, s
            yield {"completion": comp}, "2", x
            if not (n.isascii() and n.isdigit() and d.isascii() and d.isdigit()):
                continue
            opts = {"completion": comp}
            for w in range(len(x.encode()), len(x.encode()) + 17):
                yield dict(opts, work=w), "1", x
            for t in range(10):
                yield dict(opts, tokens=t), "1", x
            for b in (0, 1, 2, 3, 4, 16, 62, 63, 64):
                yield dict(opts, bits=b), "1", x
            yield dict(opts, depth=0), "1", x


def check_fractions(stage):
    Verifier, *_ = load(stage)
    base = ROOT / "builds/old/fraction.jsonl.gz"
    old = stage == "old"
    out = ROOT / "builds" / stage
    h = sha256()
    cache = {}
    changes = 0
    with gzip.open(base, "wb" if old else "rb", compresslevel=1) as f:
        for i, (opts, k, x) in enumerate(generate()):
            cfg = tuple(opts.items())
            if cfg not in cache:
                cache[cfg] = Verifier(workers=1, **opts)
            result = pack(payload(cache[cfg].verify(k, x)))
            h.update(result)
            if old:
                f.write(result)
            else:
                expected = f.readline()
                if expected != result:
                    changes += 1
                    if changes <= 4:
                        print(opts, k, x, expected, result)
        if not old:
            assert not f.readline()
    report = {"n": i + 1, "changes": changes, "digest": h.hexdigest()}
    print(report)
    (out / "fraction.json").write_text(json.dumps(report, indent=2))
    assert changes == 0


def check_edges(stage):
    package = stage.resolve() / "verimath"
    sys.path.insert(0, str(package.parent))
    from verimath import Verifier, _native

    assert Path(_native.__file__).resolve().parent == package
    hashes = sha256()
    counts = Counter()
    engines = {}

    def engine(**config):
        key = tuple(config.items())
        if key not in engines:
            engines[key] = Verifier(cache_size=0, workers=1, timeout_ms=5000, **config)
        return engines[key]

    def record(group, key, answer, result, extra=None):
        payload = [
            group,
            key,
            answer,
            result.status,
            result.equivalent,
            result.message,
            result.side,
            result.offset,
            result.witness,
            result.explain(key, answer),
            extra,
        ]
        data = json.dumps(payload, ensure_ascii=True, separators=(",", ":")).encode("ascii")
        hashes.update(data + b"\n")
        counts[group] += 1

    numerators = [0, 1, 2**63 - 1, 2**63, 10**19 - 1, 10**19, 2**64 - 1, 2**64, 2**127, 2**128 + 1]
    valid = []
    for n in numerators:
        for places in (0, 1, 18, 19, 20, 37, 63, 64, 128):
            whole, fractional = divmod(n, 10**places)
            for omitted in (False, True):
                text = ("0" * 33 + str(whole)) if not omitted or whole else ""
                if places:
                    text = text + "." + f"{fractional:0{places}d}" + "0" * 13
                elif not text:
                    text = "0"
                for sign in (1, -1):
                    actual = ("-" if sign < 0 else "") + text
                    exact = Fraction(sign * n, 10**places)
                    key = str(exact)
                    result = engine(bits=4096).verify(key, actual)
                    assert result.equivalent is True, (key, actual, result.status, result.message)
                    record("decimals", key, actual, result)
                    miss = str(exact + Fraction(1, 10**places))
                    result = engine(bits=4096).verify(miss, actual)
                    assert result.equivalent is False, (miss, actual, result.status, result.message)
                    record("decimals", miss, actual, result)
                    valid.append(actual)
    for bits in (0, 1, 8, 18, 19, 20, 31, 32, 63, 64, 65, 127, 128, 129, 256):
        for text in valid[::11]:
            result = engine(bits=bits).verify("1", text)
            record("limit_bits", str(bits), text, result)
    for text in (
        ".",
        "..",
        "0..1",
        ".0.0",
        "0.0_1",
        "+.0",
        "-.0",
        "０.１",
        "1.0٠",
        "0.0☃",
        "0.0, 0.1",
        "0.0000000000000000000000000000000000000+",
        "0" * 1000 + "1.0",
        "." + "0" * 1000 + "1",
        "." + "0" * 4096 + "1",
    ):
        for completion in (False, True):
            actual = "解答. Final answer: " + r"\boxed{" + text + "}" if completion else text
            result = engine(completion=completion).verify("0", actual)
            record("malformed_offsets", "0", actual, result)
    for tol in (
        "0",
        "0000.0000",
        ".0",
        "000.0000000000000000001",
        "000.00000000000000000001",
        "9999999999999999999.0",
        "10000000000000000000.0",
        "000.0000000000000000000000000001",
    ):
        exact = Fraction(tol)
        for delta, expected in ((0, True), (1, False)):
            answer = str(exact + delta)
            result = engine(abs_tol=tol).verify("0", answer)
            assert result.equivalent is expected
            record("tolerance", tol, answer, result)
    points = {Fraction(sign * n, d) for sign in (1, -1) for n in numerators[1:] for d in numerators[1:]}
    for value in sorted(points):
        key, actual = f"t<({value})", f"t<=({value})"
        result, witness = engine(variable="t").inspect(key, actual)
        assert result.equivalent is False, (key, actual, result.status, result.message)
        point = [witness.variable, witness.value, witness.in_expected, witness.in_actual]
        assert point == ["t", str(value), False, True], point
        record("boundary_witness", key, actual, result, point)
    return {
        "native": sha256(Path(_native.__file__).read_bytes()).hexdigest(),
        "digest": hashes.hexdigest(),
        "cases": sum(counts.values()),
        "groups": dict(counts),
    }


if __name__ == "__main__":
    stage = sys.argv[1]
    check_front(stage, "--sample" in sys.argv)
    check_fractions(stage)
    result = check_edges(ROOT / "builds" / stage)
    assert result["digest"] == "27271126fb29c6588f6c479d4b7359f535f655aec0496e57d22d3d9134d482ea"
    (ROOT / "builds" / stage / "edges.json").write_text(json.dumps(result, indent=2))
