# /// script
# requires-python = ">=3.11"
# dependencies = ["polars==2.2.0", "verimath==0.1.0rc33"]
# [tool.uv.sources]
# verimath = { index = "verimath-release" }
# [[tool.uv.index]]
# name = "verimath-release"
# url = "https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.33"
# format = "flat"
# explicit = true
# ///
"""Find repeated multiple-choice questions whose keys select different option text."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import sys

import polars as pl
from verimath import Verifier


# Keep case, punctuation, mathematical spacing and repeated option values.
OPTION = r"(?s)^\s*([A-Z])\s*[).:]\s*(.+?)\s*$"


def review_choice_keys(paths):
    """Return (findings, counts) for local AQuA-style Parquet files, in input row order."""
    paths = [Path(path) for path in paths]
    if not paths or len({p.resolve() for p in paths}) != len(paths):
        raise ValueError("supply one or more distinct Parquet files")
    scans, has_rationale = [], {}
    for path in paths:
        scan = pl.scan_parquet(path, glob=False)
        schema = scan.collect_schema()
        for name, dtype in {"question": pl.String, "options": pl.List(pl.String), "correct": pl.String}.items():
            if schema.get(name) != dtype:
                raise ValueError(f"{path}: expected {name} of type {dtype}")
        has_rationale[str(path)] = "rationale" in schema
        if has_rationale[str(path)] and schema["rationale"] not in (pl.String, pl.Null):
            raise ValueError(f"{path}: expected text in rationale")
        scans.append(scan.select("question", "options", "correct").with_row_index("row")
                     .with_columns(pl.lit(str(path)).alias("source")))

    element = pl.element().str
    frame = (pl.concat(scans)
             .with_columns(labels=pl.col("options").list.eval(element.extract(OPTION, 1)),
                           values=pl.col("options").list.eval(element.extract(OPTION, 2).str.strip_chars()))
             .select("source", "row", "question", "correct", "labels", "values").collect())
    labels, values = pl.col("labels").list, pl.col("values").list
    valid = ((pl.col("question").str.strip_chars() != "") & labels.len().is_between(2, 26)
             & (labels.n_unique() == labels.len()) & (labels.drop_nulls().list.len() == labels.len())
             & labels.contains(pl.col("correct")) & ~values.contains(""))
    invalid = frame.filter(~valid.fill_null(False)).head(1)
    if not invalid.is_empty():
        row = invalid.row(0, named=True)
        raise ValueError(f"{row['source']} row {row['row']}: expected a nonempty question, unique "
                         "uppercase option labels with text, and a key among those labels")

    repeated = (frame.with_columns(contents=values.sort())
                .filter(pl.struct("question", "contents").is_duplicated()))
    groups = defaultdict(list)
    for row in repeated.iter_rows(named=True):
        key = row["correct"]
        groups[row["question"], tuple(row["contents"])].append({
            "source": row["source"], "row": row["row"], "key": key,
            "value": row["values"][row["labels"].index(key)], "choices": "".join(sorted(row["labels"])),
            "rationale_status": None,
        })

    findings, wanted = [], defaultdict(dict)
    for (question, contents), rows in groups.items():
        if len({row["value"] for row in rows}) < 2:
            continue
        findings.append({"question": question, "option_texts": list(contents), "rows": rows})
        for row in rows:
            wanted[row["source"]][row["row"]] = row

    # Read explanations only for rows in conflicting groups. Arrow row numbers
    # are local to each original file, including when files have the same name.
    graders = {}
    for source, matches in wanted.items():
        if not has_rationale[source]:
            continue
        review = (pl.scan_parquet(source, glob=False).select("rationale").with_row_index("row")
                  .filter(pl.col("row").is_in(list(matches))).collect())
        for index, rationale in review.iter_rows():
            if rationale is None:
                continue
            row = matches[index]
            alphabet = row["choices"]
            if alphabet not in graders:
                graders[alphabet] = Verifier(choices=alphabet, completion=True)
            row["rationale_status"] = graders[alphabet].verify(row["key"], rationale).status

    summary = dict(rows=frame.height, repeated_groups=len(groups), repeated_rows=repeated.height,
                   conflicting_groups=len(findings), flagged_rows=sum(len(f["rows"]) for f in findings))
    return findings, summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("parquet", nargs="+", type=Path)
    args = parser.parse_args()
    try:
        findings, summary = review_choice_keys(args.parquet)
    except (OSError, ValueError, pl.exceptions.PolarsError) as error:
        parser.exit(2, f"{error}\n")
    for group in findings:
        print(json.dumps(group, ensure_ascii=True))
    print(json.dumps(summary), file=sys.stderr)
    return int(bool(findings))


if __name__ == "__main__":
    raise SystemExit(main())
