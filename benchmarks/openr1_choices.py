"""Grade complete generations from questions that actually declare single-letter options."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys
from time import perf_counter_ns

from openr1 import DATASET, REVISION

# Require one consistent marker style, one marker per label, and a complete
# A..D, A..E or A..F alphabet. Read only the question and reference here.
MARKERS = [re.compile(p, re.M) for p in (
    r"^[ \t]*\(([A-F])\)[ \t]+", r"^[ \t]*([A-F])[:.)][ \t]+",
    r"^[ \t]*([A-F])[ \t]+", r"\\textbf\{\(([A-F])\)\s*\}",
)]
SHARDS = ("fc09ca74674fdb9b2586b562ec494b94a80b90a899e3550492b952a213e7e7aa",
          "9c3aa4f99ccc3c3a9a3ca7e9da5d88335fc4a062e1f2972d9099b7cacf56b7ea")


def choices_for(row):
    if row["question_type"] != "MCQ" or not re.fullmatch("[A-F]", row["answer"].strip()):
        return None
    alphabets = {"".join(sorted(pattern.findall(row["problem"]))) for pattern in MARKERS}
    eligible = alphabets.intersection({"ABCD", "ABCDE", "ABCDEF"})
    if len(eligible) == 1:
        labels = eligible.pop()
        if row["answer"].strip() in labels:
            return labels
    return None


def terminal_label(completion, labels):
    """Read the submitted identifier independently, including inline final boxes."""
    text = completion.strip()
    if text.startswith("<think>"):
        _, closed, text = text.partition("</think>")
        if not closed:
            return None
    text = text.strip()
    if text.count(r"\boxed{") == 1:
        head, tail = text.split(r"\boxed{")
        tail = tail.strip().removesuffix(".").strip()
        for left, right in ((r"\[", r"\]"), (r"\(", r"\)"), ("$$", "$$"), ("$", "$")):
            if tail.endswith(right):
                if not head.rstrip().endswith(left):
                    return None
                tail = tail[:-len(right)].rstrip()
                break
        if not tail.endswith("}"):
            return None
        label = tail[:-1].strip()
    elif r"\boxed{" not in text and text:
        line = text.splitlines()[-1].strip()
        label = re.sub(r"^(?:(?:final )?answer:|final:|the (?:final |correct )?answer is\b:?)\s*",
                       "", line, flags=re.I).rstrip(".").strip()
        for left, right in (("$$", "$$"), ("$", "$"), (r"\(", r"\)"), (r"\[", r"\]")):
            if label.startswith(left) and label.endswith(right):
                label = label[len(left):-len(right)].strip()
                break
    else:
        return None
    label = re.sub(r"^\\(?:text|mathrm|textbf)\{\s*([^{}]+?)\s*\}$", r"\1", label)
    label = re.sub(r"^\(\s*([A-Z])\s*\)$", r"\1", label)
    return label if len(label) == 1 and label in labels else None


def measure(rows, use_choices):
    from verimath import Verifier
    default = Verifier(completion=True)
    graders = {alphabet: Verifier(completion=True, choices=alphabet) if use_choices else default
               for alphabet in {r[0] for r in rows}}
    ready = [(graders[labels], ref, completion) for labels, ref, completion in rows]

    def sweep():
        return [v.verify(ref, completion).status for v, ref, completion in ready]

    return dict(version=version("verimath"), python=platform.python_version(), **timed(sweep, 21))


def timed(sweep, repeats):
    statuses = sweep()
    times = []
    for _ in range(repeats):
        start = perf_counter_ns()
        outcomes = sweep()
        times.append(perf_counter_ns() - start)
        if outcomes != statuses:
            raise RuntimeError("verdicts changed between sweeps")
    return dict(statuses=statuses, samples_ns=times, median_ms=statistics.median(times)/1e6,
                p95_ms=sorted(times)[(95 * repeats + 99) // 100 - 1]/1e6)


def math_verify(rows):
    from math_verify import StringExtractionConfig, parse, verify
    configs = {labels: [StringExtractionConfig(strings=tuple(labels), lowercase=False)]
               for labels in {r[0] for r in rows}}
    def read(text, config):
        return parse(text, extraction_config=config, parsing_timeout=None, raise_on_error=True)
    references = {(labels, ref): read(ref, configs[labels]) for labels, ref in {(a, r) for a, r, _ in rows}}
    def grade(labels, ref, completion):
        # Give both engines the documented leading-reasoning-block convention.
        text = completion.strip()
        if text.startswith("<think>"):
            _, closed, text = text.partition("</think>")
            if not closed:
                return None
        candidate = read(text, configs[labels])
        if not candidate:
            return None
        return verify(references[labels, ref], candidate, timeout_seconds=None, raise_on_error=True)
    def sweep():
        return [grade(*row) for row in rows]
    return dict(version=version("math-verify"), **timed(sweep, 5))


def main():
    import pyarrow.parquet as pq
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shard", type=Path)
    parser.add_argument("--shard-index", type=int, choices=(0, 1), required=True)
    parser.add_argument("--baseline-python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    with args.shard.open("rb") as f:
        digest = hashlib.sha256()
        for block in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != SHARDS[args.shard_index]:
        raise ValueError("unexpected shard contents")
    pairs, identities = [], []
    scanned = 0
    with pq.ParquetFile(args.shard) as table:
        for batch in table.iter_batches(columns=["uuid", "question_type", "problem", "answer", "generations"],
                                        batch_size=32):
            for row in batch.to_pylist():
                index = scanned
                scanned += 1
                labels = choices_for(row)
                if labels:
                    ref = row["answer"]
                    completion = row["generations"][0]
                    pairs.append((labels, ref, completion))
                    identities.append((index, row["uuid"], terminal_label(completion, labels)))
    if not pairs:
        raise ValueError("no eligible questions")
    baseline = json.loads(subprocess.check_output([str(args.baseline_python), __file__, "--baseline"],
                          input=json.dumps(pairs).encode(), timeout=120))
    candidate = measure(pairs, True)
    upstream = math_verify(pairs)
    upstream_statuses = upstream.pop("statuses")
    upstream_counts = Counter()
    controls = Counter()
    from verimath import Verifier
    control_graders = {labels: Verifier(choices=labels, completion=True) for labels in {r[0] for r in pairs}}
    outcomes = hashlib.sha256()
    counts = Counter()
    examples = {}
    baseline["outcomes"] = Counter(baseline.pop("statuses"))
    for (labels, ref, text), (index, uuid, letter), status, other in zip(
            pairs, identities, candidate.pop("statuses"), upstream_statuses, strict=True):
        truth = None if letter is None else letter == ref.strip()
        if letter is not None:
            changed = labels[(labels.index(letter) + 1) % len(labels)]
            controls[control_graders[labels].verify(changed, text).status] += 1
        if truth is None:
            upstream_counts["unlabelled_abstention" if other is None else "unlabelled_decision"] += 1
        elif other is None:
            upstream_counts["abstained_match" if truth else "abstained_mismatch"] += 1
        elif other == truth:
            upstream_counts["confirmed_match" if truth else "confirmed_mismatch"] += 1
        else:
            upstream_counts["false_negative" if truth else "false_positive"] += 1
        decided = status in ("equivalent", "not_equivalent")
        if truth is None:
            category = "unlabelled_decision" if decided else "unlabelled_abstention"
        elif decided:
            if (status == "equivalent") != truth:
                category = "wrong_decision"
            else:
                category = "confirmed_match" if truth else "confirmed_mismatch"
        else:
            category = "abstained_match" if truth else "abstained_mismatch"
        counts[category] += 1
        record = [index, uuid, labels, ref, letter, status]
        outcomes.update((json.dumps(record) + "\n").encode())
        if len(examples.setdefault(category, [])) < 5:
            examples[category].append(record)
    upstream["counts"] = upstream_counts
    data = dict(dataset=DATASET, revision=REVISION, shard_index=args.shard_index,
                shard_sha256=digest.hexdigest(), generation=0, scanned=scanned, eligible=len(pairs),
                platform=platform.platform(), baseline=baseline, candidate=candidate, counts=counts,
                math_verify=upstream, changed_reference_controls=controls,
                ordered_outcomes_sha256=outcomes.hexdigest(), examples=examples)
    args.output.write_text(json.dumps(data, indent=2) + "\n", encoding="utf8")
    print(args.shard_index, len(pairs), counts, candidate["median_ms"])


if __name__ == "__main__":
    if sys.argv[1:] == ["--baseline"]:
        print(json.dumps(measure(json.load(sys.stdin.buffer), False)))
    else:
        main()
