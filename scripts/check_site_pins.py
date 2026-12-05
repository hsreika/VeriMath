"""Report whether the protected main branch is ready to deploy its published site."""
import json
from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def ready(pins, package):
    versions = [pins[key] for key in ("documentation", "registry", "browser")]
    if len(set(versions)) != 1:
        raise ValueError("Documentation, registry and browser pins must agree")
    published = versions[0]
    for version in (published, package):
        if not re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", version):
            raise ValueError(f"Expected a stable version, got {version!r}")
    for key in ("module_sha256", "checker_sha256"):
        if not re.fullmatch(r"[0-9a-f]{64}", pins[key]):
            raise ValueError(f"Invalid {key}")
    if tuple(map(int, published.split("."))) > tuple(map(int, package.split("."))):
        raise ValueError("Published pins are ahead of the source package")
    return published == package


if __name__ == "__main__":
    pins = json.loads((ROOT / "website/published.json").read_bytes())
    package = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    print("true" if ready(pins, package) else "false")
