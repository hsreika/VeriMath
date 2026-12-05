"""Verify every uploaded draft asset against the selected successful CI runs. Read-only."""
import argparse
import hashlib

from stage_release import add_source_arguments, api, build_manifest, metadata_files, tag_commit, validate_source


def draft_snapshot(release_id, tag, sha):
    path = f"releases/{release_id}"
    release = api(path)
    if not release["draft"] or release["tag_name"] != tag or release["target_commitish"] != sha:
        raise ValueError(f"Expected an unpublished {tag} draft targeting {sha}")
    # GitHub ignores target_commitish when a tag already exists. Check its actual commit.
    for ref in api(f"git/matching-refs/tags/{tag}"):
        if ref["ref"] == f"refs/tags/{tag}" and tag_commit(ref) != sha:
            raise ValueError(f"Existing tag {tag} points elsewhere")
    assets = api(f"{path}/assets?per_page=100")
    return {a["name"]: (a["id"], a["state"], a["size"], a["digest"]) for a in assets}


def verify(args):
    manifest = build_manifest(args)
    expected = {a["file"]: (a["bytes"], a["sha256"]) for a in manifest["artifacts"]}
    for name, data in metadata_files(manifest).items():
        expected[name] = len(data), hashlib.sha256(data).hexdigest()
    tag = f"v{args.version}"
    assets = draft_snapshot(args.release_id, tag, args.sha)
    if set(assets) != set(expected):
        missing = sorted(expected.keys() - assets.keys())
        extra = sorted(assets.keys() - expected.keys())
        raise ValueError(f"Missing assets: {missing}. Unexpected assets: {extra}.")
    for name, (size, digest) in expected.items():
        asset_id, state, remote_size, remote_digest = assets[name]
        if (state, remote_size, remote_digest) != ("uploaded", size, f"sha256:{digest}"):
            raise ValueError(f"Draft inventory mismatch for {name}")
        raw = api(f"releases/assets/{asset_id}", download=True, accept="application/octet-stream")
        if len(raw) != size or hashlib.sha256(raw).hexdigest() != digest:
            raise ValueError(f"Downloaded draft bytes differ for {name}")
    if assets != draft_snapshot(args.release_id, tag, args.sha):
        raise ValueError("Draft changed during verification")
    print(f"Verified {len(assets)} draft downloads for {tag} at {args.sha} on {args.branch}.")
    print(f"Release manifest SHA-256: {expected['release-manifest.json'][1]}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    add_source_arguments(parser)
    parser.add_argument("--release-id", required=True, type=int)
    args = parser.parse_args()
    validate_source(parser, args)
    verify(args)
