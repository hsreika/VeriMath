"""Build searchable static reference pages and bundle the checksum-pinned public playground."""
import argparse
import hashlib
import html
from io import BytesIO
import json
from pathlib import Path
import posixpath
import re
import shutil
from urllib.parse import urlsplit
from urllib.request import urlopen
from zipfile import ZipFile

import markdown
from markdown.extensions.toc import slugify_unicode

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "website"
REPO = "https://github.com/hsreika/VeriMath"
BASE = "https://hsreika.github.io/VeriMath/"
GUIDES = {"Install": "install", "Python": "python", "JavaScript": "node", "Rust": "rust", "CLI": "cli",
          "Mathematical semantics": "semantics", "Math-Verify migration": "compat", "Stable API": "api",
          "OpenR1": "openr1", "Hugging Face Datasets": "huggingface-datasets", "veRL": "verl"}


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


def frame(title, path, body, versions):
    base = "../" * path.count("/")
    nav = f'<a href="{base}docs/install.html">Docs</a><a href="{base}checker.html">Playground</a><a href="{base}benchmarks/stable.html">Benchmarks</a>'
    return f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="description" content="Exact mathematical answer verification for AI evaluation and training.">
<title>{html.escape(title)} · VeriMath</title><link rel="stylesheet" href="{base}site.css"><link rel="canonical" href="{BASE}{path}">
</head><body data-base="{base}"><a class="skip" href="#main">Skip to content</a>
<header><a class="brand" href="{base}index.html"><b aria-hidden="true">v</b> VeriMath</a><nav aria-label="Primary">{nav}
<div class="search"><input type="search" id="search" aria-label="Search documentation" placeholder="Search docs"><ul id="hits" aria-label="Search results" hidden></ul></div></nav></header>
<main id="main">{body}</main><footer>Docs {versions['documentation']} · Registry {versions['registry']} · Playground {versions['browser']}
<a href="{REPO}">GitHub</a><a href="{base}llms.txt">Machine-readable docs</a></footer>
<script type="module" src="{base}site.js"></script></body></html>"""


def links(source, rendered, pages):
    def replace(match):
        attr, raw = match.groups()
        url = urlsplit(html.unescape(raw))
        if url.scheme or url.netloc or not url.path:
            return match[0]
        target = posixpath.normpath(posixpath.join(posixpath.dirname(source), url.path))
        if target in pages:
            dest = posixpath.relpath(pages[target], posixpath.dirname(pages[source]) or ".")
        else:
            if not (ROOT / target).exists():
                raise ValueError(f"{source} links to missing repository path {target}")
            media = attr == "src" or target.endswith((".mp4", ".gif", ".cast"))
            dest = (f"https://raw.githubusercontent.com/hsreika/VeriMath/main/" if media else f"{REPO}/blob/main/") + target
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
    for name in ("site.css", "site.js", "published.json"):
        shutil.copyfile(ASSETS / name, out / name)
    (out / "index.html").write_text(frame("Math answer verification", "index.html", (ASSETS / "home.html").read_text(encoding="utf-8"), versions), encoding="utf-8")
    guides = [p for p in sorted((ROOT / "docs").glob("*.md")) if p.stem not in {"pypi", "crates-io"}]
    sources = guides + sorted((ROOT / "benchmarks").glob("*.md"))
    pages = {p.relative_to(ROOT).as_posix(): p.relative_to(ROOT).with_suffix(".html").as_posix() for p in sources}
    search, summary = [], ["# VeriMath", "", "Exact math answer verification. Documentation " + versions["documentation"] + ".", ""]
    for source, target in pages.items():
        text = (ROOT / source).read_text(encoding="utf-8")
        title = next(line[2:].strip() for line in text.splitlines() if line.startswith("# "))
        rendered = markdown.markdown(text, extensions=["tables", "fenced_code", "toc", "sane_lists"],
                                     extension_configs={"toc": {"slugify": slugify_unicode}})
        side = "".join(f'<a href="../docs/{slug}.html">{label}</a>' for label, slug in GUIDES.items())
        body = f'<div class="layout"><aside aria-label="Guides"><strong>Guides</strong>{side}</aside><article>{links(source, rendered, pages)}</article></div>'
        page = out / target
        page.parent.mkdir(exist_ok=True)
        page.write_text(frame(title, target, body, versions), encoding="utf-8")
        plain = " ".join(html.unescape(re.sub(r"<[^>]+>", " ", rendered)).lower().split())
        search.append(dict(title=title, url=target, text=plain))
        summary.append(f"- [{title}]({BASE}{target}): [Markdown]({BASE}{source})")
        (out / source).write_text(text, encoding="utf-8")
    (out / "llms.txt").write_text("\n".join(summary) + "\n", encoding="utf-8")
    (out / "search.json").write_text(json.dumps(search, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"Built {len(pages)} searchable guides and benchmarks with published browser engine {release}.")


if __name__ == "__main__":
    main()
