"""Convert a local OpenR1-Math-220k Parquet shard to VeriMath batch records."""
import argparse
from collections.abc import Iterator, Mapping
from functools import lru_cache
from itertools import islice
import json
import os
from pathlib import Path
import re
import sys
from tempfile import NamedTemporaryFile
from typing import BinaryIO

from verimath import Verifier
from verimath._rubrics import rule_columns, validate_values

_COLUMNS = ("uuid", "problem", "answer", "question_type", "generations")
# Read the whole key. A label in an explanation or a multi-select key is ambiguous.
_KEY = re.compile(r"(?:\\(?:text|mathrm|textbf)\{\s*(?:\(([A-Z])\)|([A-Z]))\s*\}"
                  r"|\(([A-Z])\)|([A-Z]))\.?")
_MARKERS = re.compile(r"(?m)^[ \t]*(?:\(([A-Z])\)[ \t]+|([A-Z])([:.)])[ \t]+|([A-Z])[ \t]+)"
                      r"|\\textbf\{\(([A-Z])\)[ \t]*\}")


def _choices(problem: str, key: str) -> str | None:
    match = _KEY.fullmatch(key.strip())
    if match is None or len(problem) > 65_536:
        return None
    letter = next(label for label in match.groups() if label is not None)
    # Read the last run of one marker style. The stem can contain labels of
    # its own (e.g. a proof step "I."); two complete lists are ambiguous.
    complete = ("ABCD", "ABCDE", "ABCDEF")
    previous_style = None
    labels: list[str] = []
    for m in _MARKERS.finditer(problem):
        paren, punctuated, punctuation, bare, bold = m.groups()
        if paren:
            style, label = "()", paren
        elif punctuated:
            style, label = punctuation, punctuated
        elif bare:
            style, label = "bare", bare
        else:
            style, label = "bold", bold
        if style != previous_style:
            if "".join(sorted(labels)) in complete:
                return None
            labels.clear()
            previous_style = style
        labels.append(label)
    alphabet = "".join(sorted(labels))
    return alphabet if alphabet in complete and letter in alphabet else None


_REQUEST = re.compile(
    r"(?:^|[.,;:!?]\s+)(?:(?:find|determine|give|state) the "
    r"(?:(?:cartesian )?coordinates of (?:(?:point )?(?-i:[A-Z]|\$[A-Z]\$|\\\(\s*[A-Z]\s*\\\))|the midpoint|the vertex|"
    r"the cent(?:er|re)|the point of intersection|this fixed point)|"
    r"(?P<ordered>ordered (?:pair|triple)))|"
    r"(?:give|write|express|state) (?:your|the) (?:answer|result|solution) "
    r"(?:as an (?P<shape>ordered (?:pair|triple)|interval)|in (?P<interval>interval notation)))"
    r"[.?!]?\Z", re.IGNORECASE | re.ASCII)
_INTERVAL_REQUEST = re.compile(
    r"(?:^|[.,:]\s+)(?:(?:find|give|express|write) the (?:solution set|domain|range|solution)"
    r"(?P<subject>[^?!;]{0,512}?) in interval notation|"
    r"the solution set of the inequality (?P<inequality>[^?!;]{1,512}) represented as an interval is|"
    r"\(write the (?:answer|result) in interval form\))[.?!]?\Z", re.IGNORECASE | re.ASCII)
_OTHER_TASK = re.compile(
    r"\b(?:find|determine|give|state|express|prove|show|calculate|compute|evaluate|"
    r"round|approximate|instead|not|never|either|or|polar|spherical|cylindrical|"
    r"part|parts|respectively|ordered pair|ordered triple|interval notation)\b"
    r"|(?:^|\s)\$?\((?:[1-9]|ii?|iii|iv|[ab])\)\$?\s|[?;\x60]", re.IGNORECASE | re.ASCII)


def _pair_type(problem: str, key: str) -> str | None:
    """Recognize one explicit request. Only the question can choose the type."""
    if len(problem) > 65_536 or len(key) > 4096:
        return None
    body = key.strip().removeprefix(r"\left").strip()
    if not body.startswith(("(", "[")) or not body.endswith((")", "]")) or ";" in body:
        return None
    text = " ".join(problem.split())
    request = _REQUEST.search(text)
    if request is None:
        request = _INTERVAL_REQUEST.search(text)
        if request is None or _OTHER_TASK.search(request["subject"] or request["inequality"] or ""):
            return None
        shape = "interval"
    else:
        shape = request["ordered"] or request["shape"] or request["interval"] or "coordinates"
    if _OTHER_TASK.search(text[:request.start()]):
        return None
    commas = body.count(",")
    if shape.lower().startswith("interval"):
        return "interval" if commas == 1 else None
    if not body.startswith("(") or not body.endswith(")") or commas not in (1, 2):
        return None
    if shape != "coordinates" and commas != (1 if shape.lower().endswith("pair") else 2):
        return None
    return "tuple"


def records(path: str | Path, *, generation: int | None = 0,
            limit: int | None = None,
            rubric_columns: Mapping[str, str] | None = None,
            infer_answer_type: bool = False) -> Iterator[dict[str, str | int | bool | None]]:
    """Yield a selected generation or, with generation=None, every response in source order.

    limit counts source questions. In all-generations mode each record carries
    its zero-based source_row and generation, including when UUIDs repeat.
    A nonempty rubric_columns mapping selects trusted author metadata instead
    of inferring choice labels. Every row must supply a mathematical rubric.
    The opt-in infer_answer_type setting recognizes a narrow set of explicit
    coordinate and interval requests without inspecting the generations.
    """
    if not isinstance(infer_answer_type, bool):
        raise TypeError("infer_answer_type must be a bool")
    if infer_answer_type and rubric_columns is not None:
        raise ValueError("choose either rubric_columns or infer_answer_type")
    if (generation is not None and generation < 0) or (limit is not None and limit < 0):
        raise ValueError("generation and limit must be nonnegative")
    try:
        import pyarrow.parquet as pq
    except ModuleNotFoundError as exc:
        if exc.name != "pyarrow":
            raise
        raise ValueError("Install the openr1 extra to read Parquet shards") from exc
    with pq.ParquetFile(path) as shard:
        missing = sorted(set(_COLUMNS).difference(shard.schema_arrow.names))
        if missing:
            raise ValueError("OpenR1 shard is missing columns: " + ", ".join(missing))
        fields = rule_columns(rubric_columns, shard.schema_arrow.names)
        if rubric_columns is not None and not fields:
            raise ValueError("rubric_columns cannot be empty")
        columns = list(_COLUMNS)
        for name, column in fields:
            if name in ("completion", "extraction") or column in _COLUMNS or column.startswith("correctness_"):
                raise ValueError(f"expected a separate author rubric column for {name!r}")
            if shard.schema_arrow.names.count(column) != 1 or column in columns:
                raise ValueError(f"ambiguous rubric column {column!r}")
            columns.append(column)

        @lru_cache(maxsize=8)
        def trusted(values):
            options = {name: value for (name, _), value in zip(fields, values, strict=True) if value is not None}
            if not options.keys() - {"require_unit"}:
                raise ValueError("missing author rubric")
            Verifier(**options, workers=1, completion=True)
            return options

        batches = shard.iter_batches(columns=columns, batch_size=32)
        source = (row for batch in batches for row in batch.to_pylist())
        for index, row in enumerate(islice(source, limit)):
            if row["uuid"] is not None and not isinstance(row["uuid"], str):
                raise ValueError(f"source row {index}: uuid must be a string or null")
            for column in ("problem", "answer", "question_type"):
                if not isinstance(row[column], str):
                    raise ValueError(f"source row {index}: {column} must be a string")
            generations = row["generations"]
            if not isinstance(generations, list):
                raise ValueError(f"source row {index}: generations must be a list")
            if generation is not None and generation >= len(generations):
                raise ValueError(f"source row {index}: missing string at generations[{generation}]")
            rubric = {}
            if fields:
                values = tuple(row[column] for _, column in fields)
                validate_values(fields, values, index)
                try:
                    rubric = trusted(values)
                except (TypeError, ValueError) as error:
                    raise ValueError(f"source row {index}: {error}") from error
            elif row["question_type"] == "MCQ":
                alphabet = _choices(row["problem"], row["answer"])
                if alphabet is not None:
                    rubric = {"choices": alphabet}
            elif infer_answer_type and row["question_type"] == "math-word-problem":
                kind = _pair_type(row["problem"], row["answer"])
                if kind is not None:
                    rubric = {"answer_type": kind, "rubric_source": "question"}
            for position in (range(len(generations)) if generation is None else (generation,)):
                actual = generations[position]
                if not isinstance(actual, str):
                    raise ValueError(f"source row {index}: missing string at generations[{position}]")
                record: dict[str, str | int | bool | None] = {
                    "id": row["uuid"], "expected": row["answer"], "actual": actual,
                    "generation": position, "completion": True,
                }
                if generation is None or fields:
                    record["source_row"] = index
                if fields:
                    record["rubric_source"] = "author"
                record.update(rubric)
                yield record


def _write(stream: BinaryIO, path: Path, generation: int | None, limit: int | None,
           infer_answer_type: bool) -> None:
    for row in records(path, generation=generation, limit=limit, infer_answer_type=infer_answer_type):
        stream.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode("utf8") + b"\n")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--generation", type=int, help="zero-based generation index (default 0)")
    selection.add_argument("--all-generations", dest="generation", action="store_const", const=None,
                           help="export every available response in question and generation order")
    parser.set_defaults(generation=0)
    parser.add_argument("--infer-answer-type", action="store_true",
                        help="use explicit coordinate or interval requests in math word problems")
    parser.add_argument("--limit", type=int, help="number of source rows to export")
    parser.add_argument("-o", "--output", type=Path, help="replace this JSONL file on success (default stdout)")
    args = parser.parse_args()
    tmp = None
    try:
        if args.output is None:
            _write(sys.stdout.buffer, args.shard, args.generation, args.limit, args.infer_answer_type)
            sys.stdout.buffer.flush()
        else:
            if args.shard.resolve() == args.output.resolve():
                raise ValueError("choose a different output path from the Parquet source")
            with NamedTemporaryFile(dir=args.output.parent, delete=False) as out:
                tmp = Path(out.name)
                _write(out, args.shard, args.generation, args.limit, args.infer_answer_type)
            os.replace(tmp, args.output)
            tmp = None
    except (OSError, ValueError) as exc:
        parser.exit(2, f"{parser.prog}: {exc}\n")
    finally:
        if tmp is not None:
            tmp.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
