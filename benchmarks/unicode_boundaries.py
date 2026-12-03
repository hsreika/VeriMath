"""Compare two installed wheels on the pinned OpenR1 exports and conflicting declarations."""
import argparse
import json
from hashlib import sha256
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from standalone_cli import digest, invoke, latency


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shards", nargs=3, type=Path, help="first-generation JSONL for shards 0, 1, 19 in order")
    parser.add_argument("--baseline-python", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    pins = json.loads(Path(__file__).with_name("binomial-counts-results.json").read_bytes())
    methods = {"baseline": [args.baseline_python.resolve(), "-Im", "verimath"],
               "candidate": [Path(sys.executable).resolve(), "-Im", "verimath"]}
    cases = [("I checked.\u00a0The correct answer is 2.\nFinal answer: 3", "inconclusive"),
             ("計算終了。**Final Answer:** 2\nFinal answer: 3", "inconclusive"),
             ("The result is 2.5.\u202fFinal answer: 3", "unsupported_expression"),
             ("I checked π.\nFinal answer: 3", "equivalent")]
    report = dict(dataset=pins["dataset"], revision=pins["revision"], field=[], controls={}, versions={})
    with TemporaryDirectory() as directory:
        work = Path(directory)
        for name, command in methods.items():
            report["versions"][name] = invoke(command, work, ["--version"]).stdout.decode().strip()
            records = b"".join(json.dumps(dict(expected="3", actual=case, completion=True)).encode() + b"\n"
                               for case, _ in cases)
            result = invoke(command, work, ["batch"], input=records)
            verdicts = [json.loads(line)["result"] for line in result.stdout.splitlines()]
            report["controls"][name] = [dict(text=text, result=v) for (text, _), v in zip(cases, verdicts, strict=True)]
            if name == "candidate":
                assert [v["status"] for v in verdicts] == [expected for _, expected in cases]
                for (text, _), verdict in zip(cases[:2], verdicts):
                    assert verdict["side"] == "actual" and verdict["offset"] == text.encode().index(b"Final answer: 3")
            print(report["versions"][name], [v["status"] for v in verdicts], flush=True)
        for source, pin in zip(args.shards, pins["field"], strict=True):
            assert digest(source) == pin["input_sha256"]
            flags = ["batch", "--workers", "4", str(source.resolve())]
            outputs = {name: invoke(command, work, flags, 2) for name, command in methods.items()}
            baseline = outputs["baseline"].stdout
            assert sha256(baseline).hexdigest() == pin["default_output_sha256"]
            assert len(baseline.splitlines()) == pin["rows"]
            candidate = outputs["candidate"].stdout
            changed = []
            for a, b in zip(baseline.splitlines(), candidate.splitlines(), strict=True):
                if a != b:
                    old, new = json.loads(a), json.loads(b)
                    assert old["id"] == new["id"] and old["line"] == new["line"]
                    changed.append(dict(id=old["id"], line=old["line"], before=old["result"], after=new["result"]))
            report["field"].append(dict(**pin, candidate_sha256=sha256(candidate).hexdigest(), changed=changed))
            print(f"Shard {pin['shard']}: {len(changed)} changed out of {pin['rows']} rows", flush=True)
            if pin["shard"] == 0 and not changed:
                report["first_shard_ms"] = latency(methods, work, flags, 2, 11)
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
