"""Convert a local OpenR1-Math-220k Parquet shard to VeriMath batch records."""
import argparse
from collections.abc import Iterator
from itertools import islice
import json
import os
from pathlib import Path
import re
import sys
from tempfile import NamedTemporaryFile
from typing import BinaryIO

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


def records(path: str | Path, *, generation: int = 0,
            limit: int | None = None) -> Iterator[dict[str, str | int | bool | None]]:
    """Yield one completion-mode batch record per source row, preserving order and UUID."""
    if generation < 0 or (limit is not None and limit < 0):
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
        batches = shard.iter_batches(columns=list(_COLUMNS), batch_size=32)
        source = (row for batch in batches for row in batch.to_pylist())
        for index, row in enumerate(islice(source, limit)):
            if row["uuid"] is not None and not isinstance(row["uuid"], str):
                raise ValueError(f"source row {index}: uuid must be a string or null")
            for column in ("problem", "answer", "question_type"):
                if not isinstance(row[column], str):
                    raise ValueError(f"source row {index}: {column} must be a string")
            generations = row["generations"]
            if (not isinstance(generations, list) or generation >= len(generations)
                    or not isinstance(generations[generation], str)):
                raise ValueError(f"source row {index}: missing string at generations[{generation}]")
            record: dict[str, str | int | bool | None] = {
                "id": row["uuid"], "expected": row["answer"], "actual": generations[generation],
                "generation": generation, "completion": True,
            }
            if row["question_type"] == "MCQ":
                alphabet = _choices(row["problem"], row["answer"])
                if alphabet is not None:
                    record["choices"] = alphabet
            yield record


def _write(stream: BinaryIO, path: Path, generation: int, limit: int | None) -> None:
    for row in records(path, generation=generation, limit=limit):
        stream.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")).encode("utf8") + b"\n")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--generation", type=int, default=0, help="zero-based generation index (default 0)")
    parser.add_argument("--limit", type=int, help="number of source rows to export")
    parser.add_argument("-o", "--output", type=Path, help="replace this JSONL file on success (default stdout)")
    args = parser.parse_args()
    tmp = None
    try:
        if args.output is None:
            _write(sys.stdout.buffer, args.shard, args.generation, args.limit)
            sys.stdout.buffer.flush()
        else:
            if args.shard.resolve() == args.output.resolve():
                raise ValueError("choose a different output path from the Parquet source")
            with NamedTemporaryFile(dir=args.output.parent, delete=False) as out:
                tmp = Path(out.name)
                _write(out, args.shard, args.generation, args.limit)
            os.replace(tmp, args.output)
            tmp = None
    except (OSError, ValueError) as exc:
        parser.exit(2, f"{parser.prog}: {exc}\n")
    finally:
        if tmp is not None:
            tmp.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
