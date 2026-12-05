# v0.2.0 release notes and publication handoff

## Announcement draft

VeriMath v0.2.0 adds exact, domain-aware comparisons for selected rational functions, multivariate polynomials, complex values, matrices, physical quantities and structured answers. A new documentation portal and local WebAssembly workspace let readers inspect all three verdicts. On the pinned OpenR1 corpus the frozen engine decided 225,973 of 456,559 generations (49.49%), up from 222,534 in v0.1.1. Independent readers checked all 3,440 new decisions against the supplied keys. The keys themselves can be incomplete or wrong. [Full evaluation](../benchmarks/release-020.md) · [Migration](migration-020.md)

## Candidate staging

The release branch builds with final package coordinates so the checked files can be examined before approval. Keep the candidate in Actions storage and an unpublished GitHub draft. Use the two successful release-branch push runs for the exact SHA and an empty local destination.

~~~sh
python scripts/stage_release.py --branch release/v0.2.0 --version 0.2.0 --sha COMMIT --verify-run VERIFY_RUN --node-run NODE_RUN --out release-assets
~~~

On Windows, set the target-specific Cargo rustflags to `-C link-arg=/Brepro` and `SOURCE_DATE_EPOCH` to the release commit time. CI relinks the regular Windows stable-ABI wheel and compares its bytes before staging. This check covers one operating system and toolchain.

The manifest binds each file to its GitHub artifact ID, workflow run, byte length and SHA-256. The site preview uses these same engine sources. The Pages workflow holds deployment while the published version trails the source. Inconsistent published pins fail validation.

## Review evidence

The release review rendered all nine supplied SVGs on light and dark backgrounds. Browser tests covered 1,241 module comparisons per browser across Chromium, Firefox and WebKit, plus the actual offline workspace. The portal was exercised at 390, 1024 and 1440 px and under the GitHub Pages base path. Axe-core 4.10.3 reported no violations in the selected WCAG A/AA rule set on six representative pages in desktop light and mobile dark configurations after keyboard scrolling was fixed. Keyboard-only and browser checks supplement that automated sample.

The checker for generated HTML also validates local documents, assets and section links. Of 211 distinct external targets, two historical npm HTML pages returned HTTP 403 to the automated client. Their exact versions exist in the npm registry API.

PyPI's public v0.1.1 provenance identifies GitHub repository `hsreika/VeriMath`, workflow `publish-pypi.yml` and environment `pypi`. The npm job requests OIDC under environment `npm`; the registry requires an authenticated package owner to read the active trust configuration. The Cargo publishing token is configured as a repository secret. Its expiry and validity cannot be inferred from its presence.

## Protected release sequence

### Prepare the draft

Create one draft for `v0.2.0` with its target set to the full tested SHA. A release-branch target is suitable for candidate review. Record the draft's numeric ID. The official repository social preview is already configured. [GitHub immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)

For a new draft, set `SHA` to the tested commit, `ASSETS` to the directory produced above and `NOTES` to a release-notes file based on the announcement. The following commands assume Bash and an authenticated GitHub CLI. Resume an existing draft by its ID and upload only missing files.

~~~sh
repo=hsreika/VeriMath
tag=v0.2.0
gh release create "$tag" --repo "$repo" --draft --target "$SHA" --title "VeriMath v0.2.0" --notes-file "$NOTES"
gh release upload "$tag" "$ASSETS"/* --repo "$repo"
~~~

Check the uploaded draft by ID with `GH_TOKEN` set for read access to the draft and Actions artifacts. This read-only command reconstructs the expected inventory from CI, downloads every asset and verifies its length and SHA-256. The 23 files are twelve wheels, one Python sdist, one crate, one npm tarball, four native CLIs, the browser ZIP, the offline checker, the release manifest and its checksum list. Missing or extra assets, a tag pointing elsewhere, and mismatched bytes fail verification.

~~~sh
python scripts/check_release_draft.py --release-id "$DRAFT_ID" --branch release/v0.2.0 \
  --version 0.2.0 --sha "$SHA" --verify-run "$VERIFY_RUN" --node-run "$NODE_RUN"
~~~

### Merge through the protected pull request

1. Obtain maintainer approval to merge the release PR into `main`. Resolve review conversations. If the base advances, update the PR branch from `main` without force-pushing and wait for the fresh GitHub Actions checks named `verify-required` and `node-required`. Merge through the PR once GitHub reports it is up to date and eligible.
2. Record the resulting **main commit SHA**. Wait for both successful **push** runs on `main` for that exact SHA. Stage again in a fresh directory using the first command with `--branch main` and the new SHA and run IDs. Compare candidate and main receipts and review differences, including changes caused by commit metadata. Run clean-install and offline smoke tests against the final files. During this interval Pages keeps serving the last published site.
3. Retarget the same **unpublished** draft to the full main SHA. Confirm by ID that it is still a draft for `v0.2.0` before editing or replacing any asset. Set the final notes. Add missing files and re-upload changed files from the main bundle. With `gh release upload`, use `--clobber` only for reviewed replacements in this draft. An interrupted upload can be resumed while it is a draft.
4. Rerun the draft checker with `--branch main`, the final main SHA and the two main run IDs. Record the draft ID, tag, main SHA, manifest digest and successful verification in the approval record. Any subsequent change to the draft or its target requires a fresh check.

### Publish the approved bytes

1. Obtain explicit maintainer publication approval for that final draft and digest. Recheck its 23 downloads immediately before publishing the existing draft. Confirm the repository still has release immutability enabled. Publishing locks the tag and its assets. Check that GitHub reports `draft: false` and `immutable: true` on the same release ID. Verify the public tag resolves to the approved main SHA and verify the public checksums. A binary correction after publication requires a new version.
2. Dispatch `publish-pypi.yml` from `main` for each approved registry using the full release SHA. The v0.2.0 workflow verifies the immutable GitHub release and its successful main CI provenance. It downloads the selected packages from that release and checks their hashes before upload. The crates.io job also compares the packaged crate byte for byte. Verify public package digests and clean installs on PyPI, npm and crates.io. If one registry fails, check which files or versions already exist and retry only the outstanding publication against the same release.

### Promote the website in a second pull request

After all public downloads and installs pass, branch from the current `main`. Update all three version fields in `website/published.json`, `module_sha256` from the public **browser ZIP**, and `checker_sha256` from the public **standalone HTML**. Update the README release-candidate wording and regenerate its benchmark SVGs; include any other tracked launch edits in this or another PR. Compare both downloads with the immutable manifest. All post-publication repository changes, including corrections and pin updates, go through protected PRs.

The mandatory Node workflow builds the site using the public downloads when the pins change and tests the actual checker, navigation and links. Keep the pin PR current with `main`, obtain maintainer approval and merge through the same required checks. Pages deploys from the merged main commit. Verify the live version, search, offline download and all three verdicts. The prior site stays available until the pin PR is merged and deployment succeeds.

## Ecosystem outreach drafts

**Context7 listing.** Index the public VeriMath repository and its stable runtime guides. Validate retrieval by asking how a caller distinguishes an unsupported expression from a proven difference. [Discovery instructions](adoption.md)

**Upstream integration proposal.** Offer an opt-in three-way verifier example for a reward or evaluation harness. Include a runnable example, explicit abstention policy, pinned dependency and a before/after replay of the upstream task. Request review from that project’s maintainers before suggesting a default change. [Integration examples](integrations.md)
