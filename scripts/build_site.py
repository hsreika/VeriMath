"""Build searchable static reference pages and bundle the checksum-pinned public playground."""
import argparse
import hashlib
import html
import json
import posixpath
import re
import shutil
from html.parser import HTMLParser
from io import BytesIO
from pathlib import Path
from textwrap import shorten
from urllib.parse import quote, unquote, urlsplit
from urllib.request import urlopen
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import markdown
import tomllib
from latex2mathml.converter import convert as mathml
from markdown.extensions.toc import slugify_unicode
from site_history import SOURCE, snapshot
from site_layout import NAV, brand, guide_body

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "website"
REPO = "https://github.com/hsreika/VeriMath"
BASE = "https://hsreika.github.io/VeriMath/"
DOWNLOAD_SUFFIXES = {".cast", ".json", ".jsonl", ".md", ".mjs", ".py", ".rs", ".txt", ".yaml"}
# Keep additional study downloads explicit, especially for active formats such as SVG.
DOWNLOAD_FILES = {
    "LICENSE",
    "benchmarks/evidence/native-rationals/performance.svg",
    "benchmarks/evidence/native-rationals/harness/bench.blood",
}


def source_bytes(name):
    path = ROOT / name
    return path.read_bytes() if path.is_file() else snapshot()[name]


def render_markdown(text):
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    text = re.sub(r"^~~~math\n(.*?)\n~~~[ \t]*$", lambda m: mathml(m[1], display="block"), text, flags=re.MULTILINE | re.DOTALL)
    rendered = markdown.markdown(text, extensions=["tables", "fenced_code", "codehilite", "toc", "sane_lists"],
                             extension_configs={"toc": {"slugify": slugify_unicode}, "codehilite": {"guess_lang": False}})
    # Native horizontal scrolling must also be reachable from a keyboard.
    return (rendered.replace("<pre>", '<pre tabindex="0">')
            .replace("<table>", '<table tabindex="0">')
            .replace("<math ", '<math tabindex="0" '))


def repository_target(source, url):
    if url.scheme or url.netloc or not url.path:
        return None
    path = posixpath.normpath(posixpath.join(posixpath.dirname(source), unquote(url.path)))
    if any(part.startswith(".") for part in path.split("/")) or path.startswith("/") or "\\" in path or ":" in path:
        raise ValueError(f"{source} links outside a public repository path: {path}")
    target = (ROOT / path).resolve()
    if not target.is_relative_to(ROOT) or not (target.is_file() or path in snapshot()):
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
        if path.suffix not in DOWNLOAD_SUFFIXES and source not in DOWNLOAD_FILES and not ((source.startswith("brand/") or source == "website/social-preview.png") and path.suffix in {".svg", ".png", ".ico"}):
            raise ValueError(f"Unsupported documentation download: {source}. Link to its public archive instead.")
        dest = out / source
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(source_bytes(source))
        published.add(source)
        if path.suffix == ".md":
            rendered = rendered_guides.get(source)
            if rendered is None:
                rendered = render_markdown(source_bytes(source).decode("utf-8"))
            downloads = MarkdownDownloads(source)
            downloads.feed(rendered)
            downloads.close()
            pending.update(downloads.targets - published)
    # Old public download URLs survive even when the current guides no longer link them.
    for name, data in snapshot().items():
        if name not in published and Path(name).suffix in DOWNLOAD_SUFFIXES:
            dest = out / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
            published.add(name)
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


def frame(title, path, body, versions, description, *, historical=False):
    base = "../" * path.count("/")
    canonical = BASE if path == "index.html" else BASE + path
    description = html.escape(description, quote=True)
    title = html.escape(title, quote=True) + " · VeriMath"
    nav = "".join(f'<a href="{base}{dest}">{label}</a>' for label, dest in NAV.items())
    nav += f'<a href="{REPO}">GitHub</a>'
    preview = '<meta name="robots" content="noindex">' if versions.get("preview") or historical else ""
    return f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
{preview}<link rel="icon" href="{base}brand/verimath-micro.svg" type="image/svg+xml"><link rel="apple-touch-icon" href="{base}brand/rendered/compact-512.png">
<script src="{base}theme.js"></script><meta name="description" content="{description}">
<title>{title}</title><link rel="stylesheet" href="{base}site.css"><link rel="canonical" href="{canonical}">
<meta property="og:type" content="website"><meta property="og:site_name" content="VeriMath">
<meta property="og:title" content="{title}"><meta property="og:description" content="{description}">
<meta property="og:url" content="{canonical}"><meta property="og:image" content="{BASE}social-preview.png">
<meta property="og:image:width" content="1280"><meta property="og:image:height" content="640">
<meta property="og:image:alt" content="VeriMath. Mathematics, verified. Exact mathematical verification for evaluation, training and research.">
<meta name="twitter:card" content="summary_large_image"><link rel="sitemap" type="application/xml" href="{BASE}sitemap.xml">
</head><body data-base="{base}"><a class="skip" href="#main">Skip to content</a>
<header class="top">{brand(base)}<button class="mobile-nav" type="button" aria-expanded="false" aria-controls="primary-nav">Menu</button>
<nav id="primary-nav" aria-label="Primary">{nav}</nav>
<div class="search"><input type="search" id="search" aria-controls="hits" aria-label="Search documentation" placeholder="Search"><span id="search-status" class="sr-only" role="status"></span><ul id="hits" aria-label="Search results" hidden></ul></div>
<button class="theme" type="button" aria-label="Toggle color theme">Theme</button></header>
<main id="main" tabindex="-1">{body}</main><footer>{brand(base)}<span class="versions">Docs {versions['documentation']} · Registry {versions['registry']} · Playground {versions['browser']}</span>
<a href="{base}docs/community.html">Community</a><a href="{base}llms.txt">Machine-readable docs</a></footer>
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
        elif attr == "src" or Path(target).suffix in DOWNLOAD_SUFFIXES or target in DOWNLOAD_FILES:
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
    parser.add_argument("--candidate-dist", type=Path, help="Preview a locally built candidate browser distribution")
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    versions = json.loads((ASSETS / "published.json").read_bytes())
    release = versions["browser"]
    package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    versions["documentation"] = package
    engine = out / "engine"
    engine.mkdir(exist_ok=True)
    verification_file = ASSETS / "google6d4ed6f53f249858.html"
    files = ("LICENSE", "THIRD-PARTY-NOTICES.txt", "verimath.js", "verimath_bg.wasm")
    if args.candidate_dist:
        (out / verification_file.name).unlink(missing_ok=True)
        release = versions["browser"] = package
        versions["preview"] = True
        versions.pop("module_sha256")

        for name in files:
            shutil.copyfile(args.candidate_dist / "browser" / name, engine / name)
        shutil.copyfile(args.candidate_dist / "verimath-checker.html", out / "checker.html")
        versions["engine_sha256"] = hashlib.sha256((engine / "verimath_bg.wasm").read_bytes()).hexdigest()
        versions["glue_sha256"] = hashlib.sha256((engine / "verimath.js").read_bytes()).hexdigest()
        versions["checker_sha256"] = hashlib.sha256((out / "checker.html").read_bytes()).hexdigest()
    else:
        data = artifact(args.release_cache, release, f"verimath-browser-{release}.zip", versions["module_sha256"])
        with ZipFile(BytesIO(data)) as archive:
            for name in files:
                (engine / name).write_bytes(archive.read(name))
        (out / "checker.html").write_bytes(artifact(args.release_cache, release, "verimath-checker.html", versions["checker_sha256"]))
        shutil.copyfile(verification_file, out / verification_file.name)
    for name in ("site.css", "site.js", "theme.js", "social-preview.png"):
        shutil.copyfile(ASSETS / name, out / name)
    shutil.copytree(ROOT / "brand", out / "brand", dirs_exist_ok=True)
    (out / "published.json").write_text(json.dumps(versions, indent=2) + "\n", encoding="utf-8")
    (out / "robots.txt").write_text(("User-agent: *\nDisallow: /\n" if versions.get("preview") else "User-agent: *\nAllow: /\nSitemap: " + BASE + "sitemap.xml\n"), encoding="utf-8")
    home = frame("Math answer verification", "index.html", (ASSETS / "home.html").read_text(encoding="utf-8"), versions,
                 "Try exact mathematical answer verification in your browser. Install VeriMath for Python, Rust or JavaScript and reproduce its evaluation benchmarks.")
    (out / "index.html").write_text(home, encoding="utf-8")
    guides = [p for p in sorted((ROOT / "docs").rglob("*.md")) if p.stem not in {"pypi", "crates-io"}]
    sources = [ROOT / n for n in ("CHANGELOG.md", "CONTRIBUTING.md", "SECURITY.md", "CODE_OF_CONDUCT.md")] + [ROOT / "examples/README.md"] + guides + sorted((ROOT / "benchmarks").rglob("*.md"))
    pages = {p.relative_to(ROOT).as_posix(): p.relative_to(ROOT).with_suffix(".html").as_posix() for p in sources}
    current = set(pages)
    old_pages = {name for name in snapshot() if name.endswith(".md") and
                 name.split("/")[0] in {"benchmarks", "docs"} and
                 name not in {"docs/pypi.md", "docs/crates-io.md"}}
    for name in sorted(old_pages - current):
        pages[name] = str(Path(name).with_suffix(".html").as_posix())
    search, summary = [], ["# VeriMath", "", "Exact math answer verification. Documentation " + versions["documentation"] + ".", ""]
    rendered_guides = {}
    for source, target in pages.items():
        text = source_bytes(source).decode("utf-8")
        title = next(line[2:].strip() for line in text.splitlines() if line.startswith("# "))
        rendered = render_markdown(text)
        rendered_guides[source] = rendered
        historical = source not in current
        content = links(source, rendered, pages)
        if historical:
            content = (f'<p><strong>Historical research record.</strong> '
                       f'<a href="{SOURCE}{source}">View the original source and reproduction files</a>.</p>' + content)
        elif source in snapshot():
            # Preserve old fragment links when a living guide changes its headings.
            original = render_markdown(snapshot()[source].decode("utf-8"))
            anchors = set(re.findall(r'<h[1-6] id="([^"]+)"', original))
            missing = sorted(anchors - set(re.findall(r' id="([^"]+)"', content)))
            if missing:
                links_to_history = "".join(f'<li id="{anchor}"><a href="{SOURCE}{source}#{anchor}">'
                                           f'{html.escape(anchor.replace("-", " "))}</a></li>' for anchor in missing)
                content += f'<details><summary>Historical sections</summary><ul>{links_to_history}</ul></details>'
        body = guide_body(target, content, pages)
        page = out / target
        page.parent.mkdir(parents=True, exist_ok=True)
        paragraph = re.search(r"<p>(.*?)</p>", rendered, re.DOTALL)
        intro = html.unescape(re.sub(r"<[^>]*>", "", paragraph[1])) if paragraph else title
        page.write_text(frame(title, target, body, versions, shorten(intro, width=180, placeholder="…"), historical=historical), encoding="utf-8")
        plain = " ".join(html.unescape(re.sub(r"<[^>]+>", " ", rendered)).lower().split())
        if not historical and not source.startswith("docs/maintainers/"):
            search.append({"title": title, "url": target, "text": plain})
        if not historical or source == "benchmarks/stable.md":
            summary.append(f"- [{title}]({BASE}{target}): [Markdown]({BASE}{source})")
    downloads = publish_markdown(out, rendered_guides)
    sitemap = ET.Element("urlset", xmlns="http://www.sitemaps.org/schemas/sitemap/0.9")
    for path in ("", "checker.html", *sorted(pages[name] for name in current)):
        ET.SubElement(ET.SubElement(sitemap, "url"), "loc").text = BASE + path
    ET.ElementTree(sitemap).write(out / "sitemap.xml", encoding="utf-8", xml_declaration=True)
    (out / "llms.txt").write_text("\n".join(summary) + "\n", encoding="utf-8")
    (out / "search.json").write_text(json.dumps(search, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"Built {len(search)} searchable guides and {len(pages) - len(current)} historical pages, {downloads} linked files and browser engine {release}.")


if __name__ == "__main__":
    main()
