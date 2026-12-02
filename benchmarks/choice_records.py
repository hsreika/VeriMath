"""Compare full AQuA rationales and replay three pinned OpenR1 generation shards."""
import argparse
from collections import Counter
from importlib.metadata import version
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

import pyarrow.parquet as pq

from openr1_choices import math_verify, terminal_label, timed

SPLITS = {
    "test": "3bb85756cac23fe0b0aba0b9fd0567a73f075d5aa5511b8bd7499d1cd8dbb4d1",
    "validation": "99605f7d8e5b322445e6585cf6f1d0144f7e8e6f1e2f99672d40dc53fd3e61f5",
    "train": "b9e0ee4d72661e3d00002553fb210938f50528b42cc72809fde18b8119c96778",
}
# Read the final letter without sharing the verifier's list of answer declarations.
LETTER = re.compile(r"(?<!\w)([A-E])[\s.()$}\\\]]*\Z")
BINARY = {"equivalent": True, "not_equivalent": False}


def aqua_worker(engine, paths):
    if engine != "math-verify":
        from verimath import Verifier
        verifier = Verifier(completion=True, choices="ABCDE", workers=1)
    report = {}
    for split, path in zip(SPLITS, paths, strict=True):
        if engine == "math-verify" and split == "train":
            continue
        table = pq.read_table(path, columns=["correct", "rationale"])
        pairs = list(zip(table["correct"].to_pylist(), table["rationale"].to_pylist(), strict=True))
        if engine == "math-verify":
            measured = math_verify([("ABCDE", key, text) for key, text in pairs])
            statuses = measured.pop("statuses")
            comparable = Counter()
            for (key, text), decision in zip(pairs, statuses, strict=True):
                label = LETTER.search(text)
                if decision is None:
                    comparable["abstained"] += 1
                elif not label:
                    comparable["decided_without_readable_letter"] += 1
                else:
                    comparable["agreed" if decision == (key == label[1]) else "disagreed"] += 1
            report[split] = {"rows": len(pairs), "terminal_letter_check": comparable, **measured}
            continue

        def sweep():
            return [verifier.verify(key, text).status for key, text in pairs]

        measured = {} if split == "train" else timed(sweep, 21)
        statuses = measured.pop("statuses") if measured else sweep()
        mismatches = []
        controls = 0
        for i, ((key, text), status) in enumerate(zip(pairs, statuses, strict=True)):
            if status not in BINARY:
                continue
            submitted = LETTER.search(text)[1]
            assert BINARY[status] == (key == submitted), (split, i, key, submitted, status)
            if key != submitted:
                mismatches.append({"index": i, "key": key, "submitted": submitted})
            if engine == "candidate":
                different = chr(65 + (ord(submitted) - 64) % 5)
                assert verifier.verify(different, text).equivalent is False
                assert verifier.verify(submitted, text).equivalent is True
                assert verifier.verify(key, f"Answer {different}\n{text}").equivalent is None
                controls += 1
        report[split] = {"rows": len(pairs), "statuses": Counter(statuses), "mismatches": mismatches,
                         "controlled_rows": controls, "codes": [s if s in BINARY else None for s in statuses],
                         **measured}
    return {"version": version("math-verify" if engine == "math-verify" else "verimath"),
            "python": platform.python_version(), "splits": report}


def openr1(paths, interpreters, work):
    from openr1_import import digest, grade
    pins = json.loads(Path(__file__).with_name("parallel-jsonl-results.json").read_bytes())
    field = []
    for source, pin in zip(paths, pins["field"], strict=True):
        assert digest(source) == pin["input_sha256"]
        files = [work / f"{i}.jsonl" for i in range(2)]
        for exe, output in zip(interpreters, files, strict=True):
            summary = grade([exe, "-Im", "verimath", "batch", "--workers", "4"], source, output)
            assert summary["rows"] == pin["rows"]
        changed = []
        with source.open("rb") as rows, files[0].open("rb") as old, files[1].open("rb") as new:
            for line, (raw, a, b) in enumerate(zip(rows, old, new, strict=True), 1):
                if a == b:
                    continue
                row, before, after = map(json.loads, (raw, a, b))
                assert before["line"] == after["line"] == line and row["id"] == after["id"] == before["id"]
                x, y = before["result"], after["result"]
                key = terminal_label(row["expected"], row["choices"])
                letter = terminal_label(row["actual"], row["choices"])
                if y["status"] in BINARY:
                    assert key and letter and BINARY[y["status"]] == (key == letter)
                changed.append(dict(line=line, before=x["status"], after=y["status"], key=key,
                                    submitted=letter, message=y["message"]))
        field.append(dict(shard=pin["shard"], rows=pin["rows"], input_sha256=pin["input_sha256"],
                          output_sha256=[digest(path) for path in files], changed=changed))
    return dict(dataset=pins["dataset"], revision=pins["revision"], field=field)


def main():
    if sys.argv[1:2] == ["--worker"]:
        print(json.dumps(aqua_worker(sys.argv[2], list(map(Path, sys.argv[3:])))))
        return
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--aqua", type=Path, nargs=3, required=True, metavar=("TEST", "VALIDATION", "TRAIN"))
    parser.add_argument("--openr1", type=Path, nargs=3, required=True, metavar=("SHARD0", "SHARD1", "SHARD19"))
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--math-verify-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    from openr1_import import digest
    assert list(map(digest, args.aqua)) == list(SPLITS.values())
    engines = dict(baseline=str(args.baseline_python.resolve()), candidate=sys.executable,
                   **{"math-verify": str(args.math_verify_python.resolve())})
    results = {name: json.loads(subprocess.check_output([exe, __file__, "--worker", name, *args.aqua], timeout=180))
               for name, exe in engines.items()}
    assert [result["version"] for result in results.values()] == ["0.1.0rc41", "0.1.0rc42", "0.9.0"]
    assert len({result["python"] for result in results.values()}) == 1
    for split in SPLITS:
        old, new = [results[name]["splits"][split] for name in ("baseline", "candidate")]
        transitions = Counter((a, b) for a, b in zip(old.pop("codes"), new.pop("codes"), strict=True) if a != b)
        new["decision_changes"] = {f"{a or 'abstain'} -> {b or 'abstain'}": n for (a, b), n in transitions.items()}
        print(split, new["statuses"], new["decision_changes"])
    with TemporaryDirectory() as work:
        replay = openr1(args.openr1, [engines["baseline"], engines["candidate"]], Path(work))
    for shard in replay["field"]:
        print(f"OpenR1 shard {shard['shard']}: {len(shard['changed'])} changed among {shard['rows']} rows")
    report = dict(aqua_revision="33301c6a050c96af81f63cad5562cb5363e88971", aqua_sha256=SPLITS,
                  platform=platform.platform(), pyarrow=version("pyarrow"), engines=results, openr1=replay)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
