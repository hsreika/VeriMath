"""Stage checked GitHub Actions artifacts and checksums for an approved release commit."""
import argparse
import hashlib
from http.client import HTTPSConnection
import json
import os
from pathlib import Path
import re
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit
from urllib.request import urlopen

REPOSITORY = "hsreika/VeriMath"


def api(path, *, download=False, accept="application/vnd.github+json"):
    headers = {"Accept": accept, "User-Agent": "VeriMath-release"}
    if token := os.environ.get("GH_TOKEN"):
        headers["Authorization"] = "Bearer " + token
    conn = HTTPSConnection("api.github.com", timeout=45)
    try:
        conn.request("GET", f"/repos/{REPOSITORY}/{path}", headers=headers)
        response = conn.getresponse()
        if download:
            if response.status == 200:
                return response.read()
            location = response.getheader("Location", "")
            if response.status not in {302, 307} or urlsplit(location).scheme != "https":
                raise RuntimeError(f"Unable to obtain artifact download ({response.status})")
            # Signed storage URLs are fetched without GitHub authorization headers.
            with urlopen(location, timeout=90) as stream:
                return stream.read(32 * 1024 * 1024)
        if response.status != 200:
            raise RuntimeError(f"GitHub returned {response.status} for {path}")
        return json.load(response)
    finally:
        conn.close()


def tag_commit(ref):
    obj = ref["object"]
    while obj["type"] == "tag":
        obj = api(f"git/tags/{obj['sha']}")["object"]
    if obj["type"] != "commit":
        raise ValueError("Release tag does not identify a commit")
    return obj["sha"]


def add_source_arguments(parser):
    parser.add_argument("--branch", choices=("main", "release/0.1.x", "release/v0.2.0"), default="main")
    parser.add_argument("--sha", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--verify-run", required=True, type=int)
    parser.add_argument("--node-run", required=True, type=int)


def validate_source(parser, args):
    if not re.fullmatch(r"[0-9a-f]{40}", args.sha) or not re.fullmatch(r"\d+\.\d+\.\d+", args.version):
        parser.error("Specify a full Git SHA and stable package version")
    if args.branch == "release/v0.2.0" and args.version != "0.2.0":
        parser.error("The frozen release branch stages only 0.2.0")
    if args.branch == "release/0.1.x" and not args.version.startswith("0.1."):
        parser.error("The maintenance branch stages only 0.1 releases")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_source_arguments(parser)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    validate_source(parser, args)
    if args.out.exists():
        parser.error("Choose a new destination for the verified release bundle")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.out.parent) as temp:
        staged = Path(temp) / "assets"
        staged.mkdir()
        collect(args, staged)
        staged.rename(args.out)


def expected_artifacts(v):
    platforms = ("win_amd64", "macosx_11_0_arm64", "manylinux2014_x86_64.manylinux_2_17_x86_64", "manylinux2014_aarch64.manylinux_2_17_aarch64")
    wheels = {f"verimath-{v}-{abi}-{platform}.whl" for abi in ("cp310-abi3", "cp314-cp314t", "cp315-abi3.abi3t") for platform in platforms}
    cli = {f"verimath-cli-{v}-{p}" for p in ("linux-arm64.tar.gz", "linux-x86_64.tar.gz", "macos-arm64.tar.gz", "windows-x86_64.zip")}
    return {"ci.yml": wheels | cli | {f"verimath-{v}.tar.gz", f"verimath-{v}.crate"},
                "node.yml": {f"verimath-{v}.tgz", "verimath-checker.html", "verimath-browser"}}


def check_run(args, workflow, number):
    run = api(f"actions/runs/{number}")
    identity = (run["path"], run["head_sha"], run["head_branch"], run["event"], run["conclusion"])
    if identity != (".github/workflows/" + workflow, args.sha, args.branch, "push", "success"):
        raise ValueError(f"Run {number} does not verify the selected release commit")


def release_filename(name, version):
    return f"verimath-browser-{version}.zip" if name == "verimath-browser" else name


def build_manifest(args):
    expected = expected_artifacts(args.version)
    receipts = []
    for workflow, number in (("ci.yml", args.verify_run), ("node.yml", args.node_run)):
        check_run(args, workflow, number)
        assets = api(f"actions/runs/{number}/artifacts?per_page=100")["artifacts"]
        selected = [a for a in assets if a["name"] in expected[workflow]]
        if len(selected) != len(expected[workflow]) or {a["name"] for a in selected} != expected[workflow]:
            raise ValueError(f"Run {number} has missing or duplicated release artifacts")
        for asset in selected:
            name = asset["name"]
            dest = release_filename(name, args.version)
            if asset["expired"] or not re.fullmatch(r"sha256:[0-9a-f]{64}", asset["digest"] or ""):
                raise ValueError(f"Missing current artifact or SHA-256 for {name}")
            receipts.append(dict(file=dest, sha256=asset["digest"][7:], bytes=asset["size_in_bytes"], artifact_id=asset["id"], workflow_run=number))
    return dict(commit=args.sha, version=args.version, repo=REPOSITORY, artifacts=sorted(receipts, key=lambda a: a["file"]))


def metadata_files(manifest):
    encoded = (json.dumps(manifest, indent=2) + "\n").encode()
    hashes = {a["file"]: a["sha256"] for a in manifest["artifacts"]}
    hashes["release-manifest.json"] = hashlib.sha256(encoded).hexdigest()
    sums = "".join(f"{hashes[name]}  {name}\n" for name in sorted(hashes)).encode()
    return {"release-manifest.json": encoded, "SHA256SUMS.txt": sums}


def collect(args, staged):
    manifest = build_manifest(args)
    receipts = manifest["artifacts"]
    for asset in receipts:
        raw = api(f"actions/artifacts/{asset['artifact_id']}/zip", download=True)
        if len(raw) != asset["bytes"] or hashlib.sha256(raw).hexdigest() != asset["sha256"]:
            raise ValueError(f"Artifact integrity check failed for {asset['file']}")
        (staged / asset["file"]).write_bytes(raw)
    for name, data in metadata_files(manifest).items():
        (staged / name).write_bytes(data)
    print(f"Staged {len(receipts)} verified build artifacts for {args.sha}.")


if __name__ == "__main__":
    main()
