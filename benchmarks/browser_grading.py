"""Compare browser verdicts with native Rust and time the offline checker and warm grading."""
import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from statistics import median
import subprocess
import sys
from time import perf_counter

from playwright.sync_api import sync_playwright
from verimath import Verifier

from gsm8k import FILES, MODELS, REV, load_data

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
from check_browser import ENGINES, load_module, serve_module


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dataset", type=Path, help="directory containing the pinned GSM8K files")
    parser.add_argument("native", type=Path, help="release-mode verimath executable")
    parser.add_argument("--dist", type=Path, default=ROOT / "dist")
    parser.add_argument("--trials", type=int, default=7)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    dataset = load_data(args.dataset)
    inputs = [{"id": f"{i // len(MODELS) + 1}/{MODELS[i % len(MODELS)]}",
               "expected": key, "actual": text} for i, (key, text, _, _) in enumerate(dataset)]
    payload = "".join(json.dumps(row) + "\n" for row in inputs).encode()
    native = str(args.native.resolve())
    raw = subprocess.run([native, "batch", "--gsm8k"], input=payload, capture_output=True, check=True)
    reference = [json.loads(line) for line in raw.stdout.splitlines()]
    pairs = [(row["expected"], row["actual"]) for row in inputs]
    expected = []
    for i, (row, source) in enumerate(zip(reference, dataset, strict=True)):
        assert (row["line"], row["id"]) == (i + 1, inputs[i]["id"])
        decision = {"equivalent": True, "not_equivalent": False}.get(row["result"]["status"])
        assert decision is None or decision is source[2]
        expected.append(dict(row["result"], equivalent=decision))
    matches = sum(row["equivalent"] is True for row in expected)
    checker = args.dist.resolve() / "verimath-checker.html"
    module = checker.parent / "browser"
    report = {
        "dataset_revision": REV, "source_sha256": FILES, "rows": len(pairs),
        "input_sha256": sha256(payload).hexdigest(),
        "normalized_output_sha256": sha256(json.dumps(reference, sort_keys=True).encode()).hexdigest(),
        "statuses": dict(Counter(row["status"] for row in expected)),
        "system": platform.platform(), "processor": platform.processor(),
        "python": platform.python_version(), "playwright": version("playwright"),
        "native_cli": subprocess.check_output([native, "--version"], text=True).strip(),
        "python_binding": version("verimath"), "wasm_bytes": (module / "verimath_bg.wasm").stat().st_size,
        "checker_bytes": checker.stat().st_size, "engines": {},
    }
    grade = Verifier(extraction="gsm8k", workers=1).verify
    native_ms = []
    for trial in range(args.trials + 1):
        start = perf_counter()
        count = sum(grade(key, answer).equivalent is True for key, answer in pairs)
        elapsed = (perf_counter() - start) * 1000
        assert count == matches
        if trial:
            native_ms.append(elapsed)
    report["python_native"] = {"warm_batch_ms": native_ms, "median_rows_per_second": len(pairs) * 1000 / median(native_ms)}
    with serve_module(module) as origin, sync_playwright() as pw:
        for name in ENGINES:
            with getattr(pw, name).launch() as browser:
                startup = []
                for _ in range(args.trials):
                    with browser.new_context(offline=True) as context:
                        page = context.new_page()
                        page.goto(checker.as_uri())
                        assert page.locator("#verdict").text_content() == "Equivalent"
                        startup.append(page.evaluate("performance.getEntriesByName('verimath-first-verdict')[0].startTime"))
                with browser.new_page() as page:
                    load_module(page, origin)
                    results = page.evaluate("""pairs => {
                        window.pairs = pairs;
                        window.grade = verimath.createVerifier({extraction: "gsm8k"});
                        return pairs.map(([key, answer]) => grade(key, answer));
                    }""", pairs)
                    for i, (actual, wanted) in enumerate(zip(results, expected, strict=True)):
                        assert actual == wanted, (name, inputs[i]["id"], actual, wanted)
                    times = []
                    for _ in range(args.trials):
                        count, elapsed = page.evaluate("""() => {
                            const start = performance.now();
                            let count = 0;
                            for (const [key, answer] of pairs) if (grade(key, answer).equivalent === true) count++;
                            return [count, performance.now() - start];
                        }""")
                        assert count == matches
                        times.append(elapsed)
                report["engines"][name] = {
                    "version": browser.version, "first_verdict_ms": startup, "median_first_verdict_ms": median(startup),
                    "warm_batch_ms": times, "median_rows_per_second": len(pairs) * 1000 / median(times),
                }
    output = json.dumps(report, indent=2) + "\n"
    print(output, end="")
    if args.output:
        args.output.write_text(output, encoding="utf-8")


if __name__ == "__main__":
    main()
