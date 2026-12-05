"""Read the immutable post-v0.2.0 source snapshot used by historical Pages URLs."""
from functools import lru_cache
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import subprocess
from urllib.request import urlopen
from zipfile import ZipFile

COMMIT = "43603f8f095f6f89624083c78cb4a98267036953"
SOURCE = f"https://github.com/hsreika/VeriMath/blob/{COMMIT}/"
ROOTS = ("benchmarks", "docs", "examples", "research", "CONTRIBUTING.md", "CHANGELOG.md")
DIGEST = "173d3b6b601cfd6c7ec86bf2686d8a517ef3dabcd4f7b6ef32f7da1eb12c99c9"
ROOT = Path(__file__).resolve().parents[1]


@lru_cache(maxsize=1)
def snapshot():
    """Use local Git objects when available. Shallow checkouts read the same GitHub snapshot."""
    command = ["git", "-c", "core.autocrlf=false", "archive", "--format=zip", COMMIT, "--", *ROOTS]
    try:
        result = subprocess.run(command, cwd=ROOT, capture_output=True)
    except FileNotFoundError:
        result = None
    if result is not None and result.returncode == 0:
        data, prefix = result.stdout, ""
    else:
        url = f"https://codeload.github.com/hsreika/VeriMath/zip/{COMMIT}"
        with urlopen(url, timeout=90) as response:
            data = response.read()
        prefix = f"VeriMath-{COMMIT}/"
    files = {}
    with ZipFile(BytesIO(data)) as archive:
        for info in archive.infolist():
            name = info.filename.removeprefix(prefix)
            if not info.is_dir() and name.split("/", 1)[0] in ROOTS:
                files[name] = archive.read(info)
    digest = sha256()
    for path, content in sorted(files.items()):
        digest.update(path.encode() + b"\0" + sha256(content).digest())
    if digest.hexdigest() != DIGEST:
        raise ValueError("Historical documentation snapshot differs from the pinned Git tree")
    return files
