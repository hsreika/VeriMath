# Release engineering

Use a release branch and a pull request into protected `main`. Package versions, public APIs, mathematical semantics and documentation pins have separate review implications. Repository organization alone does not require a package release.

## Establish the release record

Pin the final engine revision and its fixtures. Record the full source commit, toolchain and dependency versions, dataset revision, held-out partition fingerprint and benchmark methods. Put selected raw evidence under `benchmarks/evidence/vX.Y.Z/` with the report that interprets it. Keep temporary verdict streams and validation media in ignored output or CI artifacts. [Research procedures](../../benchmarks/README.md)

Run the release checks and installation tests. Wait for both GitHub Actions aggregates, `verify-required` and `node-required`, on the up-to-date PR. Obtain maintainer approval to merge. After the protected merge, verify the checks on the actual main commit and stage artifacts for that commit using the successful verify and Node workflow run IDs. [Staging program](https://github.com/hsreika/VeriMath/blob/main/scripts/stage_release.py)

## Stage, approve and publish

Create or retarget a GitHub **draft** to the full approved commit. Upload all artifacts, the release manifest and its SHA-256 list. Download the draft independently and verify the exact inventory, byte lengths and digests against CI. Record the commit and manifest digest in the approval request. A discrepancy stops publication. [Draft verifier](https://github.com/hsreika/VeriMath/blob/main/scripts/check_release_draft.py)

After explicit publication approval, publish the verified draft and immutable tag. Use the matching registry workflow for PyPI, npm and crates.io. Check registry versions, provenance where available, archive hashes and clean installations. Preserve existing tags and published artifacts. [Registry workflow](https://github.com/hsreika/VeriMath/blob/main/.github/workflows/publish-pypi.yml)

## Promote the public website

Prepare a separate PR updating `website/published.json` with the actual public browser and offline checker hashes. Validate both published downloads, the real WASM verdicts, document search and installation links. Merge only with maintainer approval through the up-to-date protected PR and required checks. Verify the deployed site after Pages completes. [Website procedure](website.md) · [Exact v0.2.0 commands and release record](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/docs/launch-020.md)
