"""Emit package checksums for a registry from the approved immutable GitHub release."""
import argparse
import hashlib
import json
import re

from stage_release import REPOSITORY, api, check_run, expected_artifacts, metadata_files, release_filename, tag_commit, validate_source


def published_manifest(args):
    tag = f"v{args.version}"
    release = api(f"releases/tags/{tag}")
    if release["draft"] or release["prerelease"] or not release["immutable"] or release["tag_name"] != tag:
        raise ValueError(f"Expected an immutable, published stable release for {tag}")
    if tag_commit(api(f"git/ref/tags/{tag}")) != args.sha:
        raise ValueError(f"{tag} does not point to the approved commit")
    asset, = (a for a in release["assets"] if a["name"] == "release-manifest.json")
    raw = api(f"releases/assets/{asset['id']}", download=True, accept="application/octet-stream")
    if asset["state"] != "uploaded" or asset["digest"] != "sha256:" + hashlib.sha256(raw).hexdigest():
        raise ValueError("Release manifest digest mismatch")
    published = json.loads(raw)
    if (published["repo"], published["commit"], published["version"]) != (REPOSITORY, args.sha, args.version):
        raise ValueError("Immutable manifest does not identify the approved release")
    receipts = {a["file"]: a for a in published["artifacts"]}
    expected = expected_artifacts(args.version)
    names = {release_filename(name, args.version) for group in expected.values() for name in group}
    if set(receipts) != names or len(receipts) != len(published["artifacts"]):
        raise ValueError("Invalid immutable release inventory")
    assets = {a["name"]: a for a in release["assets"]}
    metadata = metadata_files(published)
    if set(assets) != names | metadata.keys():
        raise ValueError("Unexpected or missing immutable release assets")
    for name, data in metadata.items():
        if assets[name]["digest"] != "sha256:" + hashlib.sha256(data).hexdigest():
            raise ValueError(f"Invalid immutable release metadata: {name}")
    for workflow, group in expected.items():
        records = [receipts[release_filename(name, args.version)] for name in group]
        run_id, = {r["workflow_run"] for r in records}
        check_run(args, workflow, run_id)
        for record in records:
            remote = assets[record["file"]]
            if (not re.fullmatch(r"[0-9a-f]{64}", record["sha256"]) or remote["state"] != "uploaded"
                    or remote["size"] != record["bytes"] or remote["digest"] != "sha256:" + record["sha256"]):
                raise ValueError(f"Immutable release asset mismatch: {record['file']}")
    return published


def registry_files(registry, version):
    if registry == "npm":
        return {f"verimath-{version}.tgz"}
    if registry == "crates-io":
        return {f"verimath-{version}.crate"}
    wheels = {name for name in expected_artifacts(version)["ci.yml"] if name.endswith(".whl")}
    return wheels | {f"verimath-{version}.tar.gz"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--registry", required=True, choices=("pypi", "npm", "crates-io"))
    args = parser.parse_args()
    args.branch = "main"
    validate_source(parser, args)
    manifest = published_manifest(args)
    names = registry_files(args.registry, args.version)
    print("dist_sums<<VERIMATH_DIGESTS")
    for item in manifest["artifacts"]:
        if item["file"] in names:
            print(f"{item['sha256']}  {item['file']}")
    print("VERIMATH_DIGESTS")
