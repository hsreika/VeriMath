"""Collect license texts from the crates selected by Cargo.lock for distribution."""
import collections
import json
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1"], cwd=root))
texts = collections.defaultdict(list)
for package in metadata["packages"]:
    if not package["source"]:
        continue
    directory = Path(package["manifest_path"]).parent
    licenses = sorted(p for p in directory.glob("LICENSE*") if p.is_file())
    if not licenses:
        raise ValueError(f"missing license text for {package['name']}")
    for path in licenses:
        content = path.read_text(encoding="utf-8-sig").strip()
        texts[content].append(f"{package['name']} {package['version']} ({path.name})")

parts = ["Third-party notices for the locked Rust workspace dependencies."]
for content, names in sorted(texts.items(), key=lambda item: sorted(item[1])):
    parts.extend(["\n" + " / ".join(sorted(names)), content])
(root/"THIRD-PARTY-NOTICES.txt").write_text("\n\n".join(parts)+"\n", encoding="utf-8")
