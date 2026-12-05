"""Measure still-abstained scalar-value headings with a boxed option in development MCQs."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

from verimath import Verifier, _native

from choice_conclusions import partitions
from openr1_choices import terminal_label
from openr1_compare import digest
from openr1_full import question_id
from openr1_gaps import development_rows
from verimath.openr1 import _choices


HEADING = re.compile(r"(?:^|\n)\s*(?:(?:Thus|Therefore|Hence|So),\s*)?the value of "
                     r"(?:\\\([^\n]{1,240}?\\\)|\$[^$\n]{1,240}\$) is\s*"
                     r"(?:\\\(|\\\[|\$\$?)?\s*$", re.I)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    revision, files, development = partitions(args.directory)
    counts, mentions = Counter(), Counter()
    distinct, graders, fingerprint = set(), {}, sha256()
    for shard, path in enumerate(files):
        for row in development_rows(path, shard, development):
            if row["question_type"] != "MCQ":
                continue
            key = row["answer"]
            alphabet = _choices(row["problem"], key)
            if not alphabet:
                continue
            if alphabet not in graders:
                graders[alphabet] = Verifier(choices=alphabet, completion=True, workers=1)
            for index, text in enumerate(row["generations"]):
                visible = text.rsplit("</think>",1)[-1]
                prefix, mark, _ = visible.rpartition(r"\boxed{")
                if not mark or not HEADING.search(prefix):
                    continue
                label, stored = terminal_label(text,alphabet), terminal_label(key,alphabet)
                if label is None or stored is None or graders[alphabet].verify(key,text).equivalent is not None:
                    continue
                prompt = question_id(row["problem"]).hex()
                distinct.add(prompt)
                counts["same label" if label == stored else "different label"] += 1
                named = set(re.findall(r"\b(?:[Oo]ption|[Cc]hoice)\s+([A-Z])\b",prefix)) & set(alphabet)
                relation = ("only selected label named" if named == {label} else "no choice named" if not named
                            else "other or multiple labels named")
                mentions[relation] += 1
                fingerprint.update(f"{shard}:{prompt}:{index}:{stored}:{label}\n".encode())
    report = dict(revision=revision, partition="development", native_sha256=digest(_native.__file__),
                  generations=sum(counts.values()), distinct_prompts=len(distinct), label_comparison=counts,
                  literal_option_or_choice_mentions=mentions, locators_sha256=fingerprint.hexdigest())
    args.output.write_text(json.dumps(report,indent=2)+"\n",encoding="utf-8")


if __name__ == "__main__":
    main()
