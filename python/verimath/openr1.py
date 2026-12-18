"""Convert a local OpenR1-Math-220k Parquet shard to VeriMath batch records."""
import argparse
from collections.abc import Iterator, Mapping
from fractions import Fraction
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
_ALPHABETS = ("ABCD", "ABCDE", "ABCDEF")


def _marker(match: re.Match[str]) -> tuple[str, str]:
    paren, punctuated, punctuation, bare, bold = match.groups()
    if paren:
        return "()", paren
    if punctuated:
        return punctuation, punctuated
    if bare:
        return "bare", bare
    return "bold", bold


def _choices(problem: str, key: str) -> str | None:
    match = _KEY.fullmatch(key.strip())
    if match is None or len(problem) > 65_536:
        return None
    letter = next(label for label in match.groups() if label is not None)
    # Read the last run of one marker style. The stem can contain labels of
    # its own (e.g. a proof step "I."); two complete lists are ambiguous.
    previous_style = None
    labels: list[str] = []
    for m in _MARKERS.finditer(problem):
        style, label = _marker(m)
        if style != previous_style:
            if "".join(sorted(labels)) in _ALPHABETS:
                return None
            labels.clear()
            previous_style = style
        labels.append(label)
    alphabet = "".join(sorted(labels))
    return alphabet if alphabet in _ALPHABETS and letter in alphabet else None


# The opt-in value rubric deliberately accepts less syntax than the math
# parser. A mixed expression or a rounded display cannot identify a label.
_RATIONAL = re.compile(r"([+-]?)(?:([0-9]+(?:\.[0-9]+|/[0-9]+)?)|"
                       r"\\[dt]?frac\{([0-9]+)\}\{([0-9]+)\})")
_UNSAFE_CHOICE = re.compile(
    r"\b(?:(?:select|choose|pick|mark) (?:all|two|three|both|[2-6])|all that|"
    r"multiple (?:answers|selections|responses)|more than one (?:answer|option)|one or more|"
    r"multi[- ]?select|(?:two|three|both) (?:answers|choices|options)|"
    r"round(?:ing|ed)?|approximate(?:ly)?|closest|nearest|"
    r"significant (?:figures|digits)|decimal places)\b")
_BOXED_LABEL = re.compile(r"\\boxed\{[ \t]*[A-Z][ \t]*\}\s*(?:\\\)|\\\]|\$\$?)?\.?\Z")
_DISPUTED = re.compile(
    r"\b(?:unsure|uncertain|guess|maybe|perhaps|probably|likely|ambiguous|inconsistent|"
    r"closest|nearest|misprint|no option|none of the|does not match|retract|ignore|"
    r"answer|choose|chose|chosen|select(?:ed|ion)?|pick(?:ed)?|go with|doubt|"
    r"option|choice|part (?:[0-9]+|[ivx]+)|"
    r"(?:the |my )(?:final |correct )?(?:result|value|solution) is|"
    r"(?:result|solution|final)(?=\s*:)|[a-f] is (?:correct|true|false|wrong|incorrect))\b")
_CONDITIONAL = re.compile(
    r"(?:if|unless|suppose|assuming|otherwise|for example|do not|never)\b", re.IGNORECASE)
_LABEL_INTRO = re.compile(
    r"(?:(?:thus|therefore|hence|so),[ \t]*)?"
    r"(?:(?:the (?:correct |final )?(?:answer|option|choice) is|(?:final )?answer:)[ \t]*)?"
    r"(?:\\\(|\\\[|\$\$?)?", re.IGNORECASE)


def _has_qualifier(pattern: re.Pattern[str], text: str) -> bool:
    # Fold ASCII once, instead of repeating case-insensitive matches at each
    # word boundary. Keep Unicode regex semantics for non-ASCII prompts.
    normalized = " ".join(text.split())
    if normalized.isascii():
        return pattern.search(normalized.lower()) is not None
    return re.search(pattern.pattern, normalized, re.IGNORECASE) is not None


def _rational(text: str) -> int | Fraction | None:
    if len(text) > 128:
        return None
    text = text.strip()
    if text.startswith("$") and text.endswith("$"):
        text = text[1:-1].strip()
    elif text.startswith(r"\(") and text.endswith(r"\)"):
        text = text[2:-2].strip()
    # Integers hash and compare exactly like their Fraction equivalents.
    if text.isascii() and text.isdecimal():
        return int(text)
    match = _RATIONAL.fullmatch(text)
    if match is None:
        return None
    sign, number, top, bottom = match.groups()
    try:
        return Fraction(sign + (number or f"{top}/{bottom}"))
    except ZeroDivisionError:
        return None


def _choice_value_key(problem: str, key: str) -> tuple[str, str] | None:
    """Build a unique value-to-label mapping without seeing a generation."""
    if len(problem) > 65_536 or (target := _rational(key)) is None:
        return None
    markers = list(islice(_MARKERS.finditer(problem), 7))
    if not 4 <= len(markers) <= 6:
        return None
    stem = problem[:markers[0].start()].strip()
    if not stem.strip("$ \t\r\n"):
        return None
    values = {}
    labels = []
    styles = set()
    for index, marker in enumerate(markers):
        style, label = _marker(marker)
        styles.add(style)
        labels.append(label)
        last = index + 1 == len(markers)
        end = len(problem) if last else markers[index + 1].start()
        field = problem[marker.end():end].strip()
        if style == "bold":
            # An inline list must be a single, fully delimited TeX span.
            if not stem.endswith("$") or not field.endswith("$" if last else r"\qquad"):
                return None
            field = field.removesuffix("$" if last else r"\qquad").strip()
            field = field.removeprefix("\\ ").strip()
        if "\n" in field or "\r" in field:
            return None
        value = _rational(field)
        if value is None or value in values:
            return None
        values[value] = label
    alphabet = "".join(sorted(labels))
    if len(styles) != 1 or alphabet not in _ALPHABETS or target not in values:
        return None
    if _has_qualifier(_UNSAFE_CHOICE, stem):
        return None
    return alphabet, values[target]


def _boxed_label(actual: str) -> bool:
    # The response selects only the representation, never the correct option.
    # Pass the original, uncut completion to the ordinary choice verifier.
    if len(actual) > 65_536:
        return False
    visible = actual.rsplit("</think>", 1)[-1].rstrip()
    box = _BOXED_LABEL.search(visible)
    if box is None or visible.count(r"\boxed{") != 1:
        return False
    # A display opener on a line of its own must not hide a qualification.
    history, _, intro = visible[:box.start()].rpartition("\n")
    if not intro.strip():
        prior, _, opener = history.rstrip().rpartition("\n")
        if opener.strip() in (r"\[", r"\(", "$", "$$"):
            history = prior
    claim, stop, tail = intro.rpartition(". ")
    if stop and re.search(r"\b(?:answer|choice|option)\b", tail, re.I):
        history += "\n" + claim + "."
        intro = tail
    if not _LABEL_INTRO.fullmatch(intro.strip()) or _has_qualifier(_DISPUTED, history):
        return False
    last = history.rstrip().rpartition("\n")[2].strip()
    if _CONDITIONAL.match(last):
        return False
    return not re.search(r"(?m)^[ \t]*[A-F](?: is (?:correct|true))?\.?[ \t]*$", history)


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
            infer_answer_type: bool = False,
            map_choice_values: bool = False) -> Iterator[dict[str, str | int | bool | None]]:
    """Yield a selected generation or, with generation=None, every response in source order.

    limit counts source questions. In all-generations mode each record carries
    its zero-based source_row and generation, including when UUIDs repeat.
    A nonempty rubric_columns mapping selects trusted author metadata instead
    of inferring choice labels. Every row must supply a mathematical rubric.
    The opt-in infer_answer_type setting recognizes a narrow set of explicit
    coordinate and interval requests without inspecting the generations.
    map_choice_values also accepts terminal boxed labels for distinct exact
    rational options with a unique value key. It preserves the original key.
    """
    if not isinstance(infer_answer_type, bool):
        raise TypeError("infer_answer_type must be a bool")
    if infer_answer_type and rubric_columns is not None:
        raise ValueError("choose either rubric_columns or infer_answer_type")
    if not isinstance(map_choice_values, bool):
        raise TypeError("map_choice_values must be a bool")
    if map_choice_values and rubric_columns is not None:
        raise ValueError("choose either rubric_columns or map_choice_values")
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
            mapped = None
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
                elif map_choice_values:
                    mapped = _choice_value_key(row["problem"], row["answer"])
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
                if mapped is not None and _boxed_label(actual):
                    record.update(choices=mapped[0], expected=mapped[1],
                                  original_expected=row["answer"], rubric_source="choice_values")
                record.update(rubric)
                yield record


def _write(stream: BinaryIO, path: Path, generation: int | None, limit: int | None,
           infer_answer_type: bool, map_choice_values: bool) -> None:
    for row in records(path, generation=generation, limit=limit,
                       infer_answer_type=infer_answer_type, map_choice_values=map_choice_values):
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
    parser.add_argument("--map-choice-values", action="store_true",
                        help="accept boxed labels for uniquely keyed exact rational MCQ options")
    parser.add_argument("--limit", type=int, help="number of source rows to export")
    parser.add_argument("-o", "--output", type=Path, help="replace this JSONL file on success (default stdout)")
    args = parser.parse_args()
    tmp = None
    try:
        if args.output is None:
            _write(sys.stdout.buffer, args.shard, args.generation, args.limit,
                   args.infer_answer_type, args.map_choice_values)
            sys.stdout.buffer.flush()
        else:
            if args.shard.resolve() == args.output.resolve():
                raise ValueError("choose a different output path from the Parquet source")
            with NamedTemporaryFile(dir=args.output.parent, delete=False) as out:
                tmp = Path(out.name)
                _write(out, args.shard, args.generation, args.limit,
                       args.infer_answer_type, args.map_choice_values)
            os.replace(tmp, args.output)
            tmp = None
    except (OSError, ValueError) as exc:
        parser.exit(2, f"{parser.prog}: {exc}\n")
    finally:
        if tmp is not None:
            tmp.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
