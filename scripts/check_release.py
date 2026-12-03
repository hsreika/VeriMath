"""Fail if the stable release coordinates drift across the distribution manifests."""
import json
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def manifest(path):
    return tomllib.loads((ROOT / path).read_text(encoding="utf-8"))


def main():
    python = manifest("pyproject.toml")["project"]
    npm = json.loads((ROOT / "bindings-node/package.json").read_bytes())
    packages = [manifest(p)["package"] for p in ("Cargo.toml", "bindings/Cargo.toml", "bindings-node/Cargo.toml")]
    if not python["name"] == npm["name"] == packages[0]["name"] == "verimath":
        raise ValueError("The three public registries must use the canonical name verimath")
    version = python["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected a stable version")
    for item in [npm, *packages]:
        if item["version"] != version:
            raise ValueError(f"Version mismatch in {item['name']}")
    for path in ("Cargo.lock", "fuzz/Cargo.lock"):
        for item in manifest(path)["package"]:
            if item["name"] in {p["name"] for p in packages}:
                if item["version"] != version:
                    raise ValueError(f"Version mismatch in {path} for {item['name']}")
    if f"version: {version}" not in (ROOT / "CITATION.cff").read_text().splitlines():
        raise ValueError("Citation metadata must match the release version")
    print(f"Verified canonical public names and matching v{version} distribution versions.")


if __name__ == "__main__":
    main()
