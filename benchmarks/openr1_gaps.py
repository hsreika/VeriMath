"""Classify the first native diagnostic on every OpenR1 development generation."""
import argparse
from collections import Counter, defaultdict
from hashlib import file_digest
from importlib.metadata import version
import json
from pathlib import Path
import re

import pyarrow.parquet as pq
from verimath import Verifier
from verimath.openr1 import _choices

from openr1_full import question_id, source

HERE = Path(__file__).resolve().parent
UNKNOWN = "unknown variable, function or command"
TOKEN = re.compile(r"\\[A-Za-z]+|\\.|[A-Za-z]+|.", re.S)
WRAPPED = re.compile(r"\\(?:text|textbf|mathrm|operatorname|mathbf|mathit|mbox)\s*\{\s*([^{}]{1,64}?)\s*\}")
UNITS = set("mm cm km kg mg ml mL mph km/h m/s cm² m² cm³ m³ degrees hours minutes seconds meters metres inches feet percent".split())
TRIG = set("sin cos tan cot sec csc arcsin arccos arctan sinh cosh tanh".split())
GREEK = set("alpha beta gamma delta epsilon varepsilon zeta eta theta vartheta iota kappa lambda mu nu xi omicron rho varrho sigma tau upsilon phi varphi chi psi omega Gamma Delta Theta Lambda Xi Pi Sigma Upsilon Phi Psi Omega".split())


def unknown_family(tail, before):
    token = TOKEN.match(tail)[0]
    word = token.removeprefix("\\")
    wrapper = WRAPPED.match(tail)
    if wrapper:
        word = wrapper[1].strip()
    if token == r"\circ" and re.search(rb"\^\s*\{?\s*$", before):
        return "degree-mark notation"
    if token == r"\%":
        return "percent notation"
    if word in {"or", "and", "otherwise", "if", "for"}:
        return "connective or condition in text"
    if word in TRIG:
        return "trigonometric or hyperbolic function"
    if word in {"exp", "log", "ln", "lg", "logarithm"}:
        return "logarithm or exponential function"
    if word in {"int", "iint", "iiint", "lim", "partial", "nabla"}:
        return "calculus or limit notation"
    if word in {"sum", "prod", "gcd", "lcm", "bmod", "pmod", "mod", "binom", "dbinom"}:
        return "discrete mathematics notation"
    if word in UNITS:
        return "unit-like spelling"
    if token.startswith("\\") and word in GREEK:
        return "Greek command"
    if re.match(r"\\(?:begin|end)\s*\{\s*cases\s*\}|\\cases\b", tail):
        return "cases environment"
    if token in {r"\begin", r"\end", r"\matrix", r"\pmatrix"}:
        return "TeX environment or array"
    if re.fullmatch(r"[A-E]", word):
        return "possible choice letter or named quantity"
    if wrapper:
        if word.lower() in {"and", "or", "or,", "and,", "otherwise", "if", "for"}:
            return "connective or condition in text"
        return "text or typography wrapper"
    if token in {r"\{", r"\}", r"\emptyset", r"\varnothing", r"\cap", r"\subset", r"\mathbb", r"\setminus", r"\mid"}:
        return "set or domain notation"
    if token in {r"\,", r"\!", r"\;", r"\:", r"\ ", r"\quad", r"\qquad", r"\left", r"\right"}:
        return "TeX spacing or delimiter"
    if word in {"pm", "mp", "approx", "equiv", "div", "circ", "cdots", "dots", "ldots"}:
        return "operator or punctuation command"
    if len(token) == 1 and token.isascii() and token.isalpha():
        if re.match(r"\s*(?:\\left\s*)?\(", tail[1:]):
            return "single Latin letter followed by parentheses"
        return "single Latin letter with undetermined meaning"
    if token.startswith("\\"):
        return "other TeX control sequence"
    return "other word or concatenated letters"


def failure_family(verdict, operand):
    message = verdict.message
    if message == UNKNOWN:
        raw = operand.encode("utf-8")
        tail = raw[verdict.offset:].decode("utf-8")
        return unknown_family(tail, raw[:verdict.offset]), TOKEN.match(tail)[0]
    if verdict.status == "resource_limit_exceeded":
        return "resource budget", None
    if verdict.side == "actual" and any(s in message for s in ("box", "choice", "answer declaration", "reasoning", "code fence", "closing dollar")):
        return "answer extraction or conflict", None
    if message == "TeX argument requires braces":
        tail = operand.encode("utf-8")[verdict.offset:].decode("utf-8")
        return ("indexed root notation" if tail.startswith("[") and re.search(
            rb"\\sqrt\s*$", operand.encode("utf-8")[:verdict.offset]) else "missing argument braces"), None
    if verdict.status == "parse_failure":
        return "malformed or unsupported syntax", None
    if any(s in message for s in ("ambiguous pair", "sequence of answers", "brace groups", "different answer types")):
        return "answer structure or domain ambiguity", None
    if any(s in message for s in ("adjacent terms", "multiplication", "group the denominator")):
        return "implicit product or denominator scope", None
    if any(s in message for s in ("radical", "rational polynomial", "powers of pi", "irrational", "exponent")):
        return "coefficient field or exponent", None
    if any(s in message for s in ("domain analysis", "affine", "absolute value")):
        return "nonlinear relation or variable denominator", None
    return "other native diagnostic", None


def development_rows(path, shard, development):
    columns = ["problem", "answer", "generations", "question_type"]
    with pq.ParquetFile(path) as table:
        for batch in table.iter_batches(columns=columns, batch_size=64):
            if shard == 18:
                # Only materialize answers and generations after applying the frozen question split.
                keep = [i for i, q in enumerate(batch.column(0).to_pylist()) if question_id(q) in development]
                batch = batch.take(keep) if keep else batch.slice(0, 0)
            yield from batch.to_pylist()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    baseline = json.loads((HERE / "openr1-v011-replay.json").read_bytes())
    manifest = json.loads((HERE / "openr1-v010-shards.json").read_bytes())
    assert version("verimath") == baseline["verimath"] == "0.1.1"
    development = set()
    shards = []
    for index, entry in enumerate(manifest["shards"]):
        path = args.directory / Path(entry["path"]).name
        with path.open("rb") as f:
            if file_digest(f, "sha256").hexdigest() != entry["sha256"]:
                raise ValueError(f"Incorrect shard digest for {path.name}")
        shards.append(path)
        if index != 18:
            development.update(question_id(r["problem"]) for r in source(path, ["problem"]))
    assert len(development) == baseline["normalized_development_prompts"]
    graders = {}
    messages, statuses = Counter(), Counter()
    trig_key_markers = Counter()
    families, unknown, tokens = defaultdict(Counter), defaultdict(Counter), defaultdict(Counter)
    questions = duplicate_rows = 0
    for shard, path in enumerate(shards):
        for row in development_rows(path, shard, development):
            questions += 1
            duplicate_rows += shard == 18
            key = row["answer"]
            choices = _choices(row["problem"], key) if row["question_type"] == "MCQ" else None
            if choices not in graders:
                graders[choices] = Verifier(completion=True, choices=choices, workers=1)
            for actual in row["generations"]:
                result = graders[choices].verify(key, actual)
                statuses[result.status] += 1
                if result.equivalent is not None:
                    continue
                side = result.side or "both"
                messages[f"{result.status} | {side} | {result.message}"] += 1
                family, token = failure_family(result, key if side == "expected" else actual)
                families[side][family] += 1
                if token is not None:
                    unknown[side][family] += 1
                    tokens[side][token] += 1
                    if side == "expected" and token in {r"\cos", r"\sin", r"\tan"}:
                        marked = re.search(r"\\pi(?![A-Za-z])|π|\\circ(?![A-Za-z])|°", key)
                        trig_key_markers["pi or degree mark in key" if marked else "no marker"] += 1
    reference = baseline["partitions"]["development"]
    assert statuses == reference["status"] and messages == reference["abstentions"]
    assert sum(sum(c.values()) for c in families.values()) == sum(messages.values())
    for side, counts in unknown.items():
        assert sum(counts.values()) == messages[f"unsupported_expression | {side} | {UNKNOWN}"]
    report = dict(dataset=baseline["dataset"], revision=manifest["revision"], version=version("verimath"),
                  pyarrow=version("pyarrow"), partition="development", questions=questions,
                  generations=statuses.total(), shard_18_duplicate_rows=duplicate_rows,
                  statuses=statuses, families=families, unknown_families=unknown, direct_trig_key_markers=trig_key_markers,
                  top_unknown_tokens={s: dict(sorted(c.items(), key=lambda kv: (-kv[1], kv[0]))[:50]) for s, c in tokens.items()})
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(questions, "development rows;", statuses.total(), "generations;", messages.total(), "abstentions")


if __name__ == "__main__":
    main()
