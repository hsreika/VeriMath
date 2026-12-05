"""Exercise theme, local math rendering and the preview engine at desktop, tablet and phone widths."""
import argparse
import json
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from check_browser import serve_module


def check(directory, screenshots):
    version = json.loads((directory / "published.json").read_bytes())["browser"]
    if screenshots:
        screenshots.mkdir(parents=True, exist_ok=True)
    with serve_module(directory) as origin, sync_playwright() as pw:
        for browser_type in (pw.chromium, pw.firefox, pw.webkit):
            with browser_type.launch() as browser:
                for width, height, theme in ((1440,900,"light"),(1024,900,"dark"),(390,844,"light"),(390,844,"dark")):
                    with browser.new_context(viewport=dict(width=width,height=height), color_scheme=theme) as context:
                        errors = []
                        page = context.new_page()
                        page.on("pageerror", lambda error: errors.append(str(error)))
                        for filename in ("index.html", "docs/first-comparison.html", "checker.html"):
                            page.goto(origin + "/" + filename)
                            expect(page.locator("html")).to_have_attribute("data-theme", theme)
                            if filename == "index.html":
                                expect(page.locator("output")).to_contain_text("Different")
                                button = page.get_by_role("button", name="Toggle color theme")
                                button.click()
                                expect(page.locator("html")).to_have_attribute("data-theme", "dark" if theme=="light" else "light")
                                button.click()
                            elif filename.startswith("docs/"):
                                expect(page.locator("math mfrac").first).to_be_visible()
                                for selector in ("article pre", "article math"):
                                    region = page.locator(selector).first
                                    region.focus()
                                    expect(region).to_be_focused()
                                expect(page.get_by_role("button",name="Copy code").first).to_be_visible()
                                expect(page.locator(".pager a").first).to_be_visible()
                            else:
                                expect(page.locator("#engineVersion")).to_have_text(version)
                                expect(page.locator("#verdict")).to_have_text("Equivalent")
                                page.get_by_label("Load an example").select_option("boundary")
                                expect(page.locator("#verdict")).to_have_text("Different")
                                page.get_by_role("button", name="Reset", exact=True).click()
                                expect(page.locator("#verdict")).to_have_text("Equivalent")
                            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (filename, width)
                            if screenshots and browser_type.name == "chromium":
                                page.screenshot(path=screenshots / f"{filename.split('/')[-1][:-5]}-{width}-{theme}.png")
                        assert not errors, errors
                print(browser_type.name, "responsive pages, themes, MathML, real verifier and reset passed", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("site", type=Path)
    parser.add_argument("--screenshots", type=Path)
    args = parser.parse_args()
    check(args.site, args.screenshots)
