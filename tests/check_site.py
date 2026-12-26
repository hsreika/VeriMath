"""Exercise the built or deployed documentation using the actual WASM engine."""
import argparse
import json
from pathlib import Path
from urllib.parse import urljoin
from xml.etree import ElementTree

from check_browser import serve_module
from playwright.sync_api import expect, sync_playwright


def check_markdown_downloads(request, origin):
    def fetch(path):
        response = request.get(urljoin(origin, path))
        assert response.ok, f"{response.status} {response.url}"
        return response.text()

    def follow(guide, target):
        assert f"]({target})" in fetch(guide), (guide, target)
        return fetch(urljoin(guide, target))

    index = {entry["url"] for entry in json.loads(fetch("search.json"))}
    assert {"benchmarks/README.html", "benchmarks/evidence/v0.2.0/README.html",
            "benchmarks/evidence/v0.3.0/README.html", "docs/roadmap.html"} <= index
    assert not {"docs/state.html", "docs/maintainers/release-engineering.html", "benchmarks/factorial-counts.html"} & index
    assert 'href="benchmarks/evidence/v0.3.0/README.html"' in fetch("index.html")
    history = fetch("benchmarks/factorial-counts.html")
    assert "Historical research record." in history and 'name="robots" content="noindex"' in history
    assert "/benchmarks/stable.md)" in fetch("llms.txt")
    baseline = json.loads(follow("benchmarks/stable.md", "openr1-v010-baseline.json"))
    assert (baseline["dataset"], baseline["generations"]) == ("open-r1/OpenR1-Math-220k", 456559)
    study = "benchmarks/evidence/native-rationals/README.md"
    figure = ElementTree.fromstring(follow(study, "performance.svg"))
    assert figure.tag == "{http://www.w3.org/2000/svg}svg"
    assert "fn main(" in follow(study, "harness/bench.blood")
    recording = follow("benchmarks/factorial-counts.md", "../examples/factorial-counts.cast")
    assert json.loads(recording.splitlines()[0])["version"] == 2
    assert any(json.loads(line)[1] == "o" for line in recording.splitlines()[1:])


def check(origin, *, video=None):
    with sync_playwright() as pw, pw.chromium.launch() as browser:
        with browser.new_context(viewport={"width": 390, "height": 844}, record_video_dir=video) as context:
            check_markdown_downloads(context.request, origin)
            page = context.new_page()
            errors = []
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.goto(urljoin(origin, "index.html"))
            canonical = "https://hsreika.github.io/VeriMath/"
            expect(page.locator('link[rel="canonical"]')).to_have_attribute("href", canonical)
            sitemap = context.request.get(urljoin(origin, "sitemap.xml"))
            assert sitemap.ok
            urls = [loc.text for loc in ElementTree.fromstring(sitemap.body()).iterfind(".//{*}loc")]
            assert len(urls) == len(set(urls)) and canonical in urls and canonical + "docs/compat.html" in urls
            preview = context.request.get(urljoin(origin, "social-preview.png"))
            assert preview.ok and preview.body().startswith(b"\x89PNG")
            page.keyboard.press("Tab")
            expect(page.get_by_role("link", name="Skip to content")).to_be_focused()
            page.keyboard.press("Enter")
            expect(page.locator("main")).to_be_focused()
            expect(page.get_by_role("heading", level=1)).to_contain_text("Mathematics,")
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
            expect(page.locator("#search-status")).to_contain_text("results")
            search.press("ArrowDown")
            expect(page.locator("#hits a").first).to_be_focused()
            page.keyboard.press("Escape")
            expect(search).to_be_focused()
            search.fill("math-verify")
            page.locator("#hits").get_by_role("link", name="Migrate a Math-Verify reward function").click()
            expect(page.locator("article h1")).to_contain_text("Migrate")
            expect(page.locator('meta[property="og:url"]')).to_have_attribute("content", canonical + "docs/compat.html")
            expect(page.locator('a[aria-current="page"]')).to_have_text("Math-Verify migration")
            if video:
                page.wait_for_timeout(1200)
            page.get_by_role("button", name="Menu", exact=True).click()
            page.get_by_role("link", name="Playground", exact=True).click()
            expect(page.locator("#verdict")).to_have_text("Equivalent")
            page.get_by_label("Answer format").select_option("completion")
            page.get_by_label("Answer key", exact=True).fill("3")
            page.get_by_label("Submitted answer").fill(r"2 \cdot\, \boxed{3}")
            page.get_by_role("button", name="Check answer").click()
            expect(page.locator("#verdict")).to_have_text("Needs review")
            page.get_by_label("Answer key", exact=True).fill("6")
            page.get_by_label("Submitted answer").fill(r"\boxed{2 \cdot 3}")
            page.get_by_role("button", name="Check answer").click()
            expect(page.locator("#verdict")).to_have_text("Equivalent")
            assert not errors, errors
            if video:
                page.wait_for_timeout(1000)
        print("Markdown downloads, mobile layout, live grades, search, migration guide and released playground passed.")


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
