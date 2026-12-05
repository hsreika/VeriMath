"""Check local HTML links, compiled assets, and case-sensitive fragment targets in a built portal."""
import argparse
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit


class References(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.links = []

    def handle_starttag(self, tag, attrs):
        data = dict(attrs)
        if "id" in data:
            self.ids.add(data["id"])
        for name in ("href", "src"):
            if name in data:
                self.links.append(data[name])


def check(site):
    site = site.resolve()
    pages = {}
    for file in site.rglob("*.html"):
        page = References()
        page.feed(file.read_text(encoding="utf-8"))
        pages[file] = page
    errors = set()
    count = 0
    for file, page in pages.items():
        for href in page.links:
            url = urlsplit(href)
            if url.scheme or url.netloc:
                continue
            dest = (file.parent / unquote(url.path)).resolve() if url.path else file
            if dest.is_dir():
                dest /= "index.html"
            count += 1
            if not dest.is_relative_to(site) or not dest.is_file():
                errors.add(f"{file.relative_to(site)} -> {href}")
            elif dest in pages and url.fragment and unquote(url.fragment) not in pages[dest].ids:
                errors.add(f"{file.relative_to(site)} -> {href}")
    print(f"{len(pages)} pages, {count} local references, {len(errors)} unresolved")
    for error in sorted(errors):
        print(error)
    return bool(errors)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("site", type=Path)
    raise SystemExit(check(parser.parse_args().site))
