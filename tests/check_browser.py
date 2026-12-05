"""Exercise both browser distributions in Chromium, Firefox and WebKit."""
import argparse
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
from threading import Thread

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ("chromium", "firefox", "webkit")


@contextmanager
def serve_module(directory):
    class Handler(SimpleHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            if self.path == "/":
                self.send_response(200)
                self.send_header("Content-Type", "text/html")
                self.end_headers()
                self.wfile.write(b"<!doctype html><title>Module test</title>")
            else:
                super().do_GET()

    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Handler, directory=directory)) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            thread.join()


def load_module(page, origin):
    page.goto(origin)
    page.evaluate("""async () => {
        const module = await import("./verimath.js");
        await module.default();
        window.verimath = module;
    }""")


def check_file(browser, checker):
    with browser.new_context(offline=True, viewport={"width": 360, "height": 800}) as context:
        page = context.new_page()
        errors, network = [], []
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.on("request", lambda req: network.append(req.url) if req.url.startswith(("http:", "https:")) else None)
        page.goto(checker.as_uri())
        verdict = page.locator("#verdict")
        expect(verdict).to_have_text("Equivalent")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        page.get_by_label("Load an example").select_option("boundary")
        expect(verdict).to_have_text("Different")
        point = page.locator("#counterexample")
        expect(point).to_have_text("x = 2/3 satisfies only the submitted answer.")
        page.get_by_label("Submitted answer").fill("3*x < 2")
        expect(point).to_be_hidden()
        page.get_by_role("button", name="Check answer").click()
        expect(verdict).to_have_text("Equivalent")
        expect(point).to_be_hidden()
        page.get_by_label("Answer key", exact=True).fill("x <= 2/3")
        page.get_by_role("button", name="Check answer").click()
        expect(point).to_have_text("x = 2/3 satisfies only the answer key.")
        page.get_by_label("Grading rule").select_option("linear_factorization")
        page.get_by_label("Answer key", exact=True).fill("x^2-1")
        for submitted, decision in [("(x-1)(x+1)", "Equivalent"), ("(x-1)(x+2)", "Different"),
                                    ("x^2-1", "Needs review")]:
            page.get_by_label("Submitted answer").fill(submitted)
            page.get_by_role("button", name="Check answer").click()
            expect(verdict).to_have_text(decision)
        page.get_by_label("Grading rule").select_option("assignments")
        page.get_by_label("Required field names").fill("width,height")
        page.get_by_label("Answer key", exact=True).fill("width=3,height=4")
        page.get_by_label("Submitted answer").fill("height=4,width=3")
        page.get_by_role("button", name="Check answer").click()
        expect(verdict).to_have_text("Equivalent")
        page.get_by_label("Submitted answer").fill("height=4")
        page.get_by_role("button", name="Check answer").click()
        expect(verdict).to_have_text("Needs review")
        page.get_by_label("Load an example").select_option("area")
        expect(verdict).to_have_text("Equivalent")
        page.get_by_label("Submitted answer").fill("10000 cm")
        page.get_by_role("button", name="Check answer").click()
        expect(verdict).to_have_text("Different")
        for example, title in [("tuples", "Equivalent"), ("periodic", "Equivalent"), ("finite", "Equivalent"), ("complex", "Equivalent"), ("choice", "Different"), ("conflict", "Needs review"), ("angle", "Equivalent")]:
            page.get_by_label("Load an example").select_option(example)
            expect(verdict).to_have_text(title)
        page.get_by_label("Submitted answer").fill("pi/3")
        expect(verdict).to_have_text("Ready to check")
        submit = page.get_by_role("button", name="Check answer")
        submit.focus()
        submit.press("Enter")
        expect(verdict).to_have_text("Needs review")
        abstention = json.loads(page.locator("#json").text_content())
        assert abstention["equivalent"] is None and abstention["side"] == "actual"
        page.get_by_label("Reference unit").fill("bogus")
        submit.click()
        expect(verdict).to_have_text("Invalid rule")
        page.get_by_label("Grading rule").select_option("complex")
        page.locator("#expected").fill("2i")
        page.get_by_label("Submitted answer").fill("sqrt(-4)")
        submit.click()
        expect(verdict).to_have_text("Equivalent")
        page.get_by_label("Grading rule").select_option("polynomial")
        page.get_by_label("Independent variables").fill("width,height")
        page.locator("#expected").fill("width*(height+1)")
        page.get_by_label("Submitted answer").fill("width*height+width")
        submit.click()
        expect(verdict).to_have_text("Equivalent")
        page.get_by_label("Grading rule").select_option("rational_function")
        page.locator("#expected").fill("x/x")
        page.get_by_label("Submitted answer").fill("1")
        submit.click()
        expect(verdict).to_have_text("Different")
        assert json.loads(page.locator("#json").text_content())["witness"] == "x = 0"
        page.get_by_label("Grading rule").select_option("count")
        page.locator("#expected").fill("20")
        page.get_by_label("Submitted answer").fill(r"\binom{6}{3}")
        submit.click()
        expect(verdict).to_have_text("Equivalent")
        page.get_by_label("Grading rule").select_option("auto")
        submit.click()
        expect(verdict).to_have_text("Needs review")
        page.get_by_label("Load an example").select_option("fraction")
        expect(verdict).to_have_text("Equivalent")
        page.get_by_label("Submitted answer").fill("π + ☃")
        submit.click()
        expect(page.locator("#location")).to_have_text("Submitted answer · line 1, column 5")
        page.get_by_text("View result JSON").click()
        expect(page.locator("#json")).to_be_visible()
        assert json.loads(page.locator("#json").text_content())["offset"] == 5
        check_source_navigation(page)
        assert not errors, errors
        assert not network, network


def check_source_navigation(page):
    submit = page.get_by_role("button", name="Check answer")
    verdict = page.locator("#verdict")
    # Browser textareas normalize pasted CRLFs. The character after π+
    # occupies four UTF-8 bytes and two textarea selection indices.
    page.locator("#extraction").select_option("completion")
    key = page.get_by_label("Answer key", exact=True)
    answer = page.get_by_label("Submitted answer", exact=True)
    key.fill("pi+1")
    answer.fill("Working 😀\r\n" * 80 + "Final answer: π+🎯")
    submit.click()
    location = page.locator("#location")
    expect(location).to_have_text("Submitted answer · line 81, column 17")
    jump = page.get_by_role("button", name="Go to source")
    answer.evaluate("el => { el.scrollTop = 0; }")
    jump.focus()
    jump.press("Enter")
    expect(answer).to_be_focused()
    assert answer.evaluate("el => el.value.slice(el.selectionStart, el.selectionEnd)") == "🎯"
    expect(answer).not_to_have_js_property("scrollTop", 0)
    page.keyboard.insert_text("1")
    expect(jump).to_be_hidden()
    submit.click()
    expect(verdict).to_have_text("Equivalent")
    # A source line can wrap across many screen lines on a narrow device.
    answer.fill("1+" * 120 + "🎯" + "+1" * 120)
    submit.click()
    expect(location).to_have_text("Submitted answer · line 1, column 241")
    jump.click()
    assert answer.evaluate("el => el.value.slice(el.selectionStart, el.selectionEnd)") == "🎯"
    assert answer.evaluate("el => 0 < el.scrollTop && el.scrollTop < el.scrollHeight - el.clientHeight")
    key.fill("π+")
    submit.click()
    expect(location).to_have_text("Answer key · line 1, column 3 (end of input)")
    jump.click()
    expect(key).to_be_focused()
    assert key.evaluate("el => el.selectionStart === el.value.length && el.selectionEnd === el.value.length")
    key.fill("1")
    answer.fill("x" * 65_537)
    submit.click()
    expect(location).to_have_text("Submitted answer")
    expect(jump).to_be_hidden()


def check_module(browser, origin):
    def fixture(name):
        return json.loads((ROOT / "fixtures" / f"{name}.json").read_text(encoding="utf-8"))

    with browser.new_page() as page:
        load_module(page, origin)
        contract = fixture("contract")
        results = page.evaluate("""rows => rows.map(row => {
            const r = verimath.verify(row.expected, row.actual, row.completion ? "completion" : "strict");
            return [r.status, r.equivalent];
        })""", contract)
        for row, result in zip(contract, results, strict=True):
            assert result == [row["status"], {"equivalent": True, "not_equivalent": False}.get(row["status"])], row
        declarations = fixture("completions") + fixture("answer-headings")
        results = page.evaluate("""rows => rows.map(row => ["completion", "final_line"].map(extraction =>
            verimath.createVerifier({extraction, choices: row.choices})(row.expected, row.actual).equivalent
        ))""", declarations)
        for row, result in zip(declarations, results, strict=True):
            assert result == [row["completion"], row["final_line"]], row["id"]
        rows = [json.loads(line) for name in ("grading-rubrics.jsonl", "greek-variables.jsonl", "assignments.jsonl", "rational-functions.jsonl", "multivariate.jsonl", "complex.jsonl", "logarithms.jsonl", "finite-set-operations.jsonl", "boxed-operands.jsonl", "inverse-trig.jsonl", "periodic.jsonl", "marked-angles.jsonl", "tuple-sets.jsonl", "choice-conclusions.jsonl", "listed-sets.jsonl", "polynomial-definitions.jsonl", "binary-answers.jsonl", "cartesian-lines.jsonl", "marked-percentages.jsonl", "named-affine.jsonl", "statement-choices.jsonl", "matrices.jsonl", "measured-quantities.jsonl", "exponential-values.jsonl", "named-polynomials.jsonl", "named-systems.jsonl")
                for line in (ROOT / "examples" / name).read_text(encoding="utf-8").splitlines()]
        page.route(origin + "/rubric-verdict.mjs", lambda route: route.fulfill(
            path=ROOT / "tests/rubric-verdict.mjs", content_type="text/javascript"))
        decisions = page.evaluate("""async rows => {
            const { rubricVerdict } = await import("./rubric-verdict.mjs");
            return rows.map(row => rubricVerdict(verimath.createVerifier, row));
        }""", rows)
        for row, decision in zip(rows, decisions, strict=True):
            assert decision == row["expected_decision"], row["id"]
        return len(contract) + 2 * len(declarations) + len(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=ROOT / "dist")
    parser.add_argument("--engine", choices=ENGINES, action="append")
    args = parser.parse_args()
    dist = args.dist.resolve()
    with serve_module(dist / "browser") as origin, sync_playwright() as pw:
        for name in args.engine or ENGINES:
            with getattr(pw, name).launch() as browser:
                check_file(browser, dist / "verimath-checker.html")
                count = check_module(browser, origin)
                print(f"{name} {browser.version}: offline UI and {count} module decisions passed", flush=True)


if __name__ == "__main__":
    main()
