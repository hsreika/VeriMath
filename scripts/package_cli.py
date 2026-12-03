"""Package a native release-mode VeriMath CLI built for a named Rust target."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[1]
TARGETS = {
    "x86_64-pc-windows-msvc": "windows-x86_64",
    "aarch64-apple-darwin": "macos-arm64",
    "x86_64-unknown-linux-gnu": "linux-x86_64",
    "aarch64-unknown-linux-gnu": "linux-arm64",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=TARGETS)
    parser.add_argument("--out", type=Path, default=Path("dist/cli"))
    args = parser.parse_args()
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--no-deps", "--locked",
                                               "--format-version", "1"], cwd=ROOT))
    version, = [p["version"] for p in meta["packages"] if p["name"] == "verimath"]
    windows = args.target.endswith("windows-msvc")
    binary = Path(meta["target_directory"]) / args.target / "release" / ("verimath.exe" if windows else "verimath")
    if subprocess.check_output([binary, "--version"], text=True).strip() != f"verimath {version}":
        raise ValueError("binary version differs from the Cargo package")
    args.out.mkdir(parents=True, exist_ok=True)
    name = args.out.resolve() / f"verimath-cli-{version}-{TARGETS[args.target]}"
    with TemporaryDirectory() as staging:
        for source in [binary, ROOT / "LICENSE", ROOT / "THIRD-PARTY-NOTICES.txt", ROOT / "examples/answers.jsonl"]:
            shutil.copy2(source, staging)
        print(shutil.make_archive(str(name), "zip" if windows else "gztar", staging))


if __name__ == "__main__":
    main()
