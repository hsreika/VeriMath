"""Build searchable static reference pages and bundle the checksum-pinned public playground."""
import argparse
import hashlib
import html
from html.parser import HTMLParser
from io import BytesIO
import json
from pathlib import Path
import posixpath
import re
import shutil
from textwrap import shorten
from urllib.parse import quote, unquote, urlsplit
from urllib.request import urlopen
from zipfile import ZipFile
from xml.etree import ElementTree as ET

import markdown
from markdown.extensions.toc import slugify_unicode

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "website"
REPO = "https://github.com/hsreika/VeriMath"
BASE = "https://hsreika.github.io/VeriMath/"
DOWNLOAD_SUFFIXES = {".cast", ".json", ".jsonl", ".md", ".mjs", ".py", ".rs", ".txt", ".yaml"}
GUIDES = {"Install": "install", "Python": "python", "JavaScript": "node", "Rust": "rust", "CLI": "cli",
          "Mathematical semantics": "semantics", "Math-Verify migration": "compat", "Stable API": "api",
          "OpenR1": "openr1", "Hugging Face Datasets": "huggingface-datasets", "veRL": "verl"}


def render_markdown(text):
    return markdown.markdown(text, extensions=["tables", "fenced_code", "toc", "sane_lists"],
                             extension_configs={"toc": {"slugify": slugify_unicode}})


def repository_target(source, url):
    if url.scheme or url.netloc or not url.path:
        return None
    path = posixpath.normpath(posixpath.join(posixpath.dirname(source), unquote(url.path)))
    if any(part.startswith(".") for part in path.split("/")) or path.startswith("/") or "\\" in path or ":" in path:
        raise ValueError(f"{source} links outside a public repository path: {path}")
    target = (ROOT / path).resolve()
    if not target.is_relative_to(ROOT) or not target.is_file():
        raise ValueError(f"{source} links to a missing or external repository file: {path}")
    return path


class MarkdownDownloads(HTMLParser):
    """Find real links after Markdown has handled code spans, fences and references."""

    def __init__(self, source):
        super().__init__()
        self.source = source
        self.targets = set()

    def handle_starttag(self, tag, attrs):
        attribute = {"a": "href", "img": "src"}.get(tag)
        value = dict(attrs).get(attribute)
        if value:
            target = repository_target(self.source, urlsplit(value))
            if target:
                self.targets.add(target)


def publish_markdown(out, rendered_guides):
    # Preserve relative URLs and the original bytes, including in linked repository guides.
    pending = set(rendered_guides)
    published = set()
    while pending:
        source = pending.pop()
        path = ROOT / source
        if path.suffix not in DOWNLOAD_SUFFIXES and source != "LICENSE":
            raise ValueError(f"Unsupported documentation download: {source}. Link to its public archive instead.")
        dest = out / source
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, dest)
        published.add(source)
        if path.suffix == ".md":
            rendered = rendered_guides.get(source)
            if rendered is None:
                rendered = render_markdown(path.read_text(encoding="utf-8"))
            downloads = MarkdownDownloads(source)
            downloads.feed(rendered)
            downloads.close()
            pending.update(downloads.targets - published)
    return len(published) - len(rendered_guides)


def artifact(cache, release, filename, digest):
    local = cache / filename if cache else None
    if local and local.exists():
        data = local.read_bytes()
    else:
        with urlopen(f"{REPO}/releases/download/v{release}/{filename}", timeout=90) as response:
            data = response.read()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Published artifact failed its SHA-256 check: {filename}")
    return data


def frame(title, path, body, versions, description):
    base = "../" * path.count("/")
    canonical = BASE if path == "index.html" else BASE + path
    description = html.escape(description, quote=True)
    title = html.escape(title, quote=True) + " · VeriMath"
    nav = f'<a href="{base}docs/install.html">Docs</a><a href="{base}checker.html">Playground</a><a href="{base}benchmarks/stable.html">Benchmarks</a>'
    return f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="description" content="{description}">
<title>{title}</title><link rel="stylesheet" href="{base}site.css"><link rel="canonical" href="{canonical}">
<meta property="og:type" content="website"><meta property="og:site_name" content="VeriMath">
<meta property="og:title" content="{title}"><meta property="og:description" content="{description}">
<meta property="og:url" content="{canonical}"><meta property="og:image" content="{BASE}social-preview.png">
<meta property="og:image:alt" content="VeriMath playground comparing two inequalities with different endpoints.">
<meta name="twitter:card" content="summary_large_image"><link rel="sitemap" type="application/xml" href="{BASE}sitemap.xml">
</head><body data-base="{base}"><a class="skip" href="#main">Skip to content</a>
<header><a class="brand" href="{base}index.html"><b aria-hidden="true">v</b> VeriMath</a><nav aria-label="Primary">{nav}
<div class="search"><input type="search" id="search" aria-controls="hits" aria-label="Search documentation" placeholder="Search docs"><span id="search-status" class="sr-only" role="status"></span><ul id="hits" aria-label="Search results" hidden></ul></div></nav></header>
<main id="main" tabindex="-1">{body}</main><footer>Docs {versions['documentation']} · Registry {versions['registry']} · Playground {versions['browser']}
<a href="{REPO}">GitHub</a><a href="{base}llms.txt">Machine-readable docs</a></footer>
<script type="module" src="{base}site.js"></script></body></html>"""


def links(source, rendered, pages):
    def replace(match):
        attr, raw = match.groups()
        url = urlsplit(html.unescape(raw))
        target = repository_target(source, url)
        if target is None:
            return match[0]
        if target in pages:
            dest = posixpath.relpath(pages[target], posixpath.dirname(pages[source]) or ".")
        elif attr == "src" or target.endswith(".cast"):
            dest = url.path
        else:
            dest = f"{REPO}/blob/main/{quote(target)}"
        if url.query:
            dest += "?" + url.query
        if url.fragment:
            dest += "#" + url.fragment
        return f'{attr}="{html.escape(dest, quote=True)}"'
    return re.sub(r'(href|src)="([^"]*)"', replace, rendered)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--release-cache", type=Path)
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    versions = json.loads((ASSETS / "published.json").read_bytes())
    release = versions["browser"]
    data = artifact(args.release_cache, release, f"verimath-browser-{release}.zip", versions["module_sha256"])
    engine = out / "engine"
    engine.mkdir(exist_ok=True)
    with ZipFile(BytesIO(data)) as archive:
        for name in ("LICENSE", "THIRD-PARTY-NOTICES.txt", "verimath.js", "verimath_bg.wasm"):
            (engine / name).write_bytes(archive.read(name))
    (out / "checker.html").write_bytes(artifact(args.release_cache, release, "verimath-checker.html", versions["checker_sha256"]))
    for name in ("site.css", "site.js", "published.json", "social-preview.png"):
        shutil.copyfile(ASSETS / name, out / name)
    home = frame("Math answer verification", "index.html", (ASSETS / "home.html").read_text(encoding="utf-8"), versions,
                 "Try exact mathematical answer verification in your browser. Install VeriMath for Python, Rust or JavaScript and reproduce its evaluation benchmarks.")
    (out / "index.html").write_text(home, encoding="utf-8")
    guides = [p for p in sorted((ROOT / "docs").glob("*.md")) if p.stem not in {"pypi", "crates-io"}]
    sources = guides + sorted((ROOT / "benchmarks").glob("*.md"))
    pages = {p.relative_to(ROOT).as_posix(): p.relative_to(ROOT).with_suffix(".html").as_posix() for p in sources}
    search, summary = [], ["# VeriMath", "", "Exact math answer verification. Documentation " + versions["documentation"] + ".", ""]
    rendered_guides = {}
    for source, target in pages.items():
        text = (ROOT / source).read_text(encoding="utf-8")
        title = next(line[2:].strip() for line in text.splitlines() if line.startswith("# "))
        rendered = render_markdown(text)
        rendered_guides[source] = rendered
        side = "".join(f'<a href="../docs/{slug}.html"' + (' aria-current="page"' if target == f"docs/{slug}.html" else '')
                       + f'>{label}</a>' for label, slug in GUIDES.items())
        body = f'<div class="layout"><aside aria-label="Guides"><strong>Guides</strong>{side}</aside><article>{links(source, rendered, pages)}</article></div>'
        page = out / target
        page.parent.mkdir(exist_ok=True)
        paragraph = re.search(r"<p>(.*?)</p>", rendered, re.S)
        intro = html.unescape(re.sub(r"<[^>]*>", "", paragraph[1])) if paragraph else title
        page.write_text(frame(title, target, body, versions, shorten(intro, width=180, placeholder="…")), encoding="utf-8")
        plain = " ".join(html.unescape(re.sub(r"<[^>]+>", " ", rendered)).lower().split())
        search.append(dict(title=title, url=target, text=plain))
        summary.append(f"- [{title}]({BASE}{target}): [Markdown]({BASE}{source})")
    downloads = publish_markdown(out, rendered_guides)
    sitemap = ET.Element("urlset", xmlns="http://www.sitemaps.org/schemas/sitemap/0.9")
    for path in ("", "checker.html", *sorted(pages.values())):
        ET.SubElement(ET.SubElement(sitemap, "url"), "loc").text = BASE + path
    ET.ElementTree(sitemap).write(out / "sitemap.xml", encoding="utf-8", xml_declaration=True)
    (out / "llms.txt").write_text("\n".join(summary) + "\n", encoding="utf-8")
    (out / "search.json").write_text(json.dumps(search, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"Built {len(pages)} searchable guides and benchmarks, {downloads} linked files and published browser engine {release}.")


if __name__ == "__main__":
    main()
