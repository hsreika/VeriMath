"""Isolate a native release stage and its matching pure Python wrappers."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

lab = Path(__file__).resolve().parent
src = Path(sys.argv[1]).resolve()
stage = lab / "builds" / sys.argv[2]
stage.mkdir(exist_ok=False, parents=True)


def sha(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def tree_hash():
    digest = hashlib.sha256()
    for part in ("src", "bindings", "python/verimath"):
        for file in sorted((src / part).rglob("*")):
            if file.suffix in (".rs", ".toml", ".py", ".pyi"):
                digest.update(file.relative_to(src).as_posix().encode() + b"\0" + file.read_bytes())
    return digest.hexdigest()


target = Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else stage / "target"
env = dict(os.environ, CARGO_TARGET_DIR=str(target))
flags = [
    "cargo",
    "build",
    "--release",
    "--locked",
    "--offline",
    "-p",
    "verimath",
    "-p",
    "verimath-python",
    "-j",
    "6",
]
meta = {
    "source_digest": tree_hash(),
    "lock": sha(src / "Cargo.lock"),
    "flags": flags,
    "rustflags": env.get("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS"),
    "rustc": subprocess.check_output(["rustc", "-Vv"], text=True),
    "python": sys.version,
    "cold": not target.exists(),
}
with (stage / "build.log").open("w") as log:
    start = time.perf_counter()
    result = subprocess.run(flags, cwd=src, env=env, stdout=log, stderr=subprocess.STDOUT, check=False)
    meta["build_s"] = time.perf_counter() - start
if result.returncode:
    print((stage / "build.log").read_text()[-2200:])
    sys.exit(result.returncode)
assert meta["source_digest"] == tree_hash()
shutil.copytree(
    src / "python/verimath",
    stage / "verimath",
    ignore=shutil.ignore_patterns("*.pyd", "*.pdb", "*.pyc", "__pycache__"),
)
for name, dest in (("_native.dll", "verimath/_native.pyd"), ("verimath.exe", "verimath.exe")):
    p = stage / dest
    shutil.copy2(target / "release" / name, p)
    meta[name] = {"bytes": p.stat().st_size, "sha256": sha(p)}
meta["adapter"] = sha(stage / "verimath/openr1.py")
(stage / "build.json").write_text(json.dumps(meta, indent=2))
print(json.dumps(meta, indent=2))
