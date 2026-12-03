"""Exercise the built or deployed documentation using the actual WASM engine."""
import argparse
from pathlib import Path
from urllib.parse import urljoin

from playwright.sync_api import expect, sync_playwright
from check_browser import serve_module


def check(origin, *, video=None):
    with sync_playwright() as pw, pw.chromium.launch() as browser:
        with browser.new_context(viewport={"width": 390, "height": 844}, record_video_dir=video) as context:
            page = context.new_page()
            errors = []
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.goto(urljoin(origin, "index.html"))
            expect(page.get_by_role("heading", level=1)).to_contain_text("Grade mathematical answers")
            output = page.locator("output")
            expect(output).to_contain_text("Different")
            if video:
                page.locator("output").scroll_into_view_if_needed()
                page.wait_for_timeout(1200)
            page.get_by_label("Answer key", exact=True).fill("1/2")
            page.get_by_label("Submitted answer").fill("0.5")
            page.get_by_role("button", name="Check answer").click()
            expect(output).to_contain_text("Equivalent")
            if video:
                page.wait_for_timeout(1200)
            page.get_by_label("Submitted answer").fill("x/x")
            page.get_by_role("button", name="Check answer").click()
            expect(output).to_contain_text("Needs review")
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            if video:
                page.wait_for_timeout(1000)
            search = page.get_by_role("searchbox")
            search.fill("math-verify")
            page.locator("#hits").get_by_role("link", name="Migrate a Math-Verify reward function").click()
            expect(page.locator("article h1")).to_contain_text("Migrate")
            if video:
                page.wait_for_timeout(1200)
            page.get_by_role("link", name="Playground", exact=True).click()
            expect(page.locator("#verdict")).to_have_text("Equivalent")
            assert not errors, errors
            if video:
                page.wait_for_timeout(1000)
        print("Mobile layout, live grades, search, migration guide and released playground passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--site", type=Path)
    source.add_argument("--url")
    parser.add_argument("--record", type=Path)
    args = parser.parse_args()
    if args.url:
        check(args.url.rstrip("/") + "/", video=args.record)
    else:
        with serve_module(args.site) as origin:
            check(origin + "/", video=args.record)
