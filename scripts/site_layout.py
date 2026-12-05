"""Navigation shared by the static documentation pages. Targets are validated at build time."""
from html import escape
from pathlib import PurePosixPath
import re

GROUPS = {
    "Getting started": {"Install": "docs/install", "First comparison": "docs/first-comparison", "Runnable workflows": "examples/README", "Upgrade to 0.2": "docs/migration-020"},
    "Core concepts": {"Verdicts and rubrics": "docs/api", "Mathematical contract": "docs/semantics"},
    "Supported mathematics": {"Domains and examples": "docs/mathematics", "Limits and roadmap": "docs/roadmap"},
    "API reference": {"Python": "docs/python", "Rust": "docs/rust", "JavaScript and TypeScript": "docs/node", "Command line": "docs/cli", "Browser": "docs/browser"},
    "Integrations": {"Integration guides": "docs/integrations", "Math-Verify migration": "docs/compat", "OpenR1": "docs/openr1", "Hugging Face Datasets": "docs/huggingface-datasets", "veRL": "docs/verl", "Inspect AI": "docs/inspect", "lm-eval": "docs/lm-eval"},
    "Research": {"Benchmark suites": "benchmarks/README", "Release evaluation": "benchmarks/evidence/v0.2.0/README", "Historical studies": "docs/research-history"},
    "Internals": {"Engine architecture": "docs/architecture"},
    "Maintainers": {"Release engineering": "docs/maintainers/release-engineering", "Website": "docs/maintainers/website"},
    "Community": {"Participate": "docs/community", "Brand reference": "docs/branding", "Changelog": "CHANGELOG"},
}
NAV = {"Docs": "docs/install.html", "Playground": "checker.html", "API": "docs/api.html", "Integrations": "docs/integrations.html", "Research": "benchmarks/evidence/v0.2.0/README.html", "Changelog": "CHANGELOG.html"}


def brand(base):
    return f'<a class="brand" href="{base}index.html" aria-label="VeriMath home"><img class="on-light" src="{base}brand/verimath-wordmark-light.svg" alt="VeriMath"><img class="on-dark" src="{base}brand/verimath-wordmark-dark.svg" alt="VeriMath"></a>'


def guide_body(target, content, pages):
    base = "../" * target.count("/")
    current = str(PurePosixPath(target).with_suffix(""))
    group = next((g for g, entries in GROUPS.items() if current in entries.values()),
                 "Research" if current.startswith("benchmarks/") else "Community")
    navigation, ordered = [], []
    for name, entries in GROUPS.items():
        items = []
        for label, path in entries.items():
            if path + ".md" not in pages:
                raise ValueError("Missing guide " + path)
            ordered.append((label, path))
            active = ' aria-current="page"' if path == current else ""
            items.append(f'<a href="{base}{path}.html"{active}>{escape(label)}</a>')
        opened = " open" if name == group else ""
        navigation.append(f'<details{opened}><summary>{name}</summary>{"".join(items)}</details>')
    headings = re.findall(r'<h2 id="([^"]+)">(.*?)</h2>', content, re.S)
    contents = "".join(f'<a href="#{anchor}">{re.sub("<[^>]+>", "", title)}</a>' for anchor, title in headings)
    toc = f'<aside class="on-page"><details open><summary>On this page</summary>{contents}</details></aside>' if contents else ""
    pager = []
    for i, (_, path) in enumerate(ordered):
        if path != current:
            continue
        for index, prefix in ((i - 1, "Previous"), (i + 1, "Next")):
            if 0 <= index < len(ordered):
                label, dest = ordered[index]
                pager.append(f'<a href="{base}{dest}.html">{prefix} · {escape(label)}</a>')
    return (f'<div class="layout"><aside class="guides" aria-label="Documentation sections"><details open class="browse">'
            f'<summary>Browse documentation</summary>{"".join(navigation)}</details></aside><article>'
            f'<div class="crumb"><a href="{base}index.html">Home</a> / {group}</div>{content}'
            f'<nav class="pager" aria-label="Adjacent guides">{"".join(pager)}</nav></article>{toc}</div>')
