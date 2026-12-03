"""Measure the offline checker's diagnostics on pinned OpenR1 responses."""
import argparse
from collections import Counter
import hashlib
from importlib.metadata import version
import json
from pathlib import Path
import platform
import random
import re
from statistics import median

from playwright.sync_api import sync_playwright
from verimath import Verifier


def sample(paths):
    pins = json.loads(Path(__file__).with_name("openr1-generations-results.json").read_bytes())["shards"]
    graders = {}
    selected = []
    counts = Counter()
    for shard, path in zip((0, 1, 19), paths, strict=True):
        with path.open("rb") as stream:
            assert hashlib.file_digest(stream, "sha256").hexdigest() == pins[str(shard)]["export_sha256"]
        groups = {"expected": [], "actual": []}
        seen = Counter()
        rng = random.Random(shard)
        with path.open("rb") as stream:
            for raw in stream:
                row = json.loads(raw)
                choices = row.get("choices")
                if choices not in graders:
                    graders[choices] = Verifier(completion=True, **({"choices": choices} if choices else {}))
                # HTML textarea values use LF for all pasted line endings.
                values = {k: row[k].replace("\r\n", "\n").replace("\r", "\n") for k in ("expected", "actual")}
                v = graders[choices].verify(**values)
                counts["responses"] += 1
                if v.offset is None:
                    continue
                seen[v.side] += 1
                counts[v.side] += 1
                group = groups[v.side]
                slot = len(group) if len(group) < 12 else rng.randrange(seen[v.side])
                if slot >= 12:
                    continue
                text = values[v.side]
                prefix = text.encode("utf-8")[:v.offset].decode("utf-8")
                line = prefix.count("\n") + 1
                column = len(prefix.rsplit("\n", 1)[-1]) + 1
                char = text[len(prefix):len(prefix) + 1]
                start = len(prefix.encode("utf-16-le")) // 2
                label = "Answer key" if v.side == "expected" else "Submitted answer"
                label += f" · line {line}, column {column}" + ("" if char else " (end of input)")
                item = dict(**values, choices=choices, coordinate=[shard, row["source_row"], row["generation"]],
                            location=label, selection=[start, start + len(char.encode("utf-16-le")) // 2],
                            verdict={k: getattr(v, k) for k in ("side", "offset", "message", "status", "equivalent", "witness")})
                if slot == len(group):
                    group.append(item)
                else:
                    group[slot] = item
        for group in groups.values():
            assert len(group) == 12
            selected.extend(group)
    return selected, counts


SWEEP = """navigate => {
    const el = id => document.getElementById(id);
    let grading = 0, jumping = 0, locations = 0;
    const differences = [];
    for (const row of window.locationCases) {
        el("kind").value = row.choices ? "choices" : "auto";
        el("choices").value = row.choices ?? "";
        el("extraction").value = "completion";
        el("expected").value = row.expected;
        el("actual").value = row.actual;
        el("checker").dispatchEvent(new Event("input"));
        el("check").focus();
        let start = performance.now();
        el("checker").requestSubmit();
        grading += performance.now() - start;
        const verdict = JSON.parse(el("json").textContent);
        if (Object.keys(row.verdict).some(k => verdict[k] !== row.verdict[k])) {
            differences.push({coordinate: row.coordinate, observed: verdict, native: row.verdict});
        }
        const button = el("goToSource");
        if (!navigate || !button || button.hidden) continue;
        const field = el(row.verdict.side);
        start = performance.now();
        button.click();
        void field.scrollTop;
        jumping += performance.now() - start;
        if (document.activeElement !== field || el("location").textContent !== row.location ||
            field.selectionStart !== row.selection[0] || field.selectionEnd !== row.selection[1] ||
            field.value !== row[row.verdict.side]) throw Error("Wrong location at " + row.coordinate);
        locations++;
    }
    return { grading, jumping, locations, differences };
}"""


def measure(browser, pages, cases, trials):
    tabs = {}
    results = {}
    with browser.new_context(offline=True, viewport={"width": 1100, "height": 800}) as context:
        for label, path in pages.items():
            page = context.new_page()
            page.goto(path.resolve().as_uri())
            page.locator("#check:enabled").wait_for()
            page.evaluate("rows => { window.locationCases = rows; }", cases)
            tabs[label] = page
            results[label] = {"grading_ms": [], "jump_ms": []}
        for trial in range(trials + 1):
            order = list(tabs)
            rotation = trial % len(order)
            for label in order[rotation:] + order[:rotation]:
                page = tabs[label]
                page.bring_to_front()
                # The common grading trial never moves focus back into the
                # operand. Exercise the new editing action in a separate pass.
                data = page.evaluate(SWEEP, False)
                navigation = page.evaluate(SWEEP, True)
                assert data["differences"] == navigation["differences"]
                assert navigation["locations"] == (len(cases) if label == "candidate" else 0)
                if label != "public":
                    assert not data["differences"]
                record = results[label]
                record.update(verified_locations=navigation["locations"], differences=data["differences"])
                if trial:
                    record["grading_ms"].append(data["grading"])
                    if navigation["locations"]:
                        record["jump_ms"].append(navigation["jumping"])
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exports", type=Path, nargs=3, help="all-generation JSONL from shards 0, 1 and 19")
    parser.add_argument("--public", type=Path, required=True, help="public RC54 HTML checker")
    parser.add_argument("--previous", type=Path, required=True, help="RC57 HTML checker before the UI change")
    parser.add_argument("--candidate", type=Path, default=Path("dist/verimath-checker.html"))
    parser.add_argument("--trials", type=int, default=9)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    pages = {label: getattr(args, label) for label in ("public", "previous", "candidate")}
    blobs = {k: path.read_bytes() for k, path in pages.items()}
    hashes = {k: hashlib.sha256(b).hexdigest() for k, b in blobs.items()}
    assert hashes["public"] == "f4364ef6a0ed09be6d6480bf35efe49cf1ad2f7beb14ac649d7ae9ff87e21bc4"
    wasm = rb'const binary = atob\("([^"]+)"\)'
    assert re.search(wasm, blobs["candidate"])[1] == re.search(wasm, blobs["previous"])[1]
    cases, counts = sample(args.exports)
    report = dict(sha256=hashes, platform=platform.platform(), cpu=platform.processor(),
                  python=platform.python_version(), verimath=version("verimath"), playwright=version("playwright"),
                  population=counts, coordinates=[row["coordinate"] for row in cases], browsers={})
    with sync_playwright() as pw:
        for engine in ("chromium", "firefox", "webkit"):
            with getattr(pw, engine).launch() as browser:
                results = measure(browser, pages, cases, args.trials)
                report["browsers"][engine] = dict(version=browser.version, builds=results)
                print(engine, "median grading milliseconds per sweep",
                      {label: round(median(r["grading_ms"]), 2) for label, r in results.items()}, flush=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
