"""List the files, Git blob IDs and byte sizes in a VeriMath revision by purpose."""
import argparse
from collections import Counter
import csv
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys


def purpose(path):
    name = path.name
    root = path.parts[0]
    if path.suffix in {".pyc", ".pyd", ".whl", ".crate"} or any(
        part in {"target", "dist", "node_modules", "__pycache__"} for part in path.parts
    ):
        return "unnecessary generated output"
    if path.suffix in {".cast", ".mp4", ".gif"}:
        return "demonstration media"
    if root in {"tests", "fixtures"} or root == "fuzz" and path.suffix == ".rs":
        return "tests"
    if root in {"src", "python"} or root in {"bindings", "bindings-node"} and (
        "src" in path.parts or name == "checker.html"
    ):
        return "production source"
    if root == "benchmarks":
        if name == "README.md":
            return "documentation"
        if re.search(r"(?:^|[-.])rc\d+", name) and path.suffix in {".md", ".json"}:
            return "historical artifacts"
        return "reproducible research evidence"
    if root in {"benches", "research"} or root == "examples" and (
        name.startswith("openr1-") or name == "reviewed-answers.jsonl"
    ):
        return "reproducible research evidence"
    if name == "CHANGELOG.md" or path.as_posix() == "docs/state.md":
        return "historical artifacts"
    if root == "brand" or name in {"AGENTS.md", "CODE_OF_CONDUCT.md"}:
        return "documentation"
    if root in {"docs", "examples"} or root == "website" and name != "requirements.txt":
        return "documentation"
    if name in {"README.md", "CONTRIBUTING.md", "SECURITY.md", "CITATION.cff"}:
        return "documentation"
    if root in {".github", "scripts"} or name in {
        ".gitignore", "Cargo.toml", "Cargo.lock", "pyproject.toml", "deny.toml",
        "LICENSE", "THIRD-PARTY-NOTICES.txt", "build.mjs", "package.json", "requirements.txt", "context7.json",
    }:
        return "required build infrastructure"
    raise ValueError(f"Review the purpose of {path} before updating the inventory")


def inventory(revision, stream):
    # Read the committed tree, independent of local files and checkout line endings.
    tree = subprocess.check_output(["git", "ls-tree", "-rlz", "--full-tree", revision])
    writer = csv.writer(stream)
    writer.writerow(["path", "category", "bytes", "git_blob"])
    counts = Counter()
    for entry in tree.split(b"\0"):
        if not entry:
            continue
        header, name = entry.split(b"\t", 1)
        _, kind, blob, size = header.split()
        if kind != b"blob":
            raise ValueError(f"Unexpected {kind!r} in the tracked tree")
        path = PurePosixPath(name.decode("utf-8"))
        category = purpose(path)
        writer.writerow([path.as_posix(), category, int(size), blob.decode("ascii")])
        counts[category] += 1
    for category, count in sorted(counts.items()):
        print(f"{count:4d}  {category}", file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", nargs="?", default="HEAD")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.output:
        with args.output.open("w", newline="", encoding="utf-8") as output:
            inventory(args.revision, output)
    else:
        inventory(args.revision, sys.stdout)
