# v0.2.0 release notes and publication handoff

## Announcement draft

VeriMath v0.2.0 adds exact, domain-aware comparisons for selected rational functions, multivariate polynomials, complex values, matrices, physical quantities and structured answers. A new documentation portal and local WebAssembly workspace let readers inspect all three verdicts. On the pinned OpenR1 corpus the frozen engine decided 225,973 of 456,559 generations (49.49%), up from 222,534 in v0.1.1. Independent readers checked all 3,440 new decisions against the supplied keys. The keys themselves can be incomplete or wrong. [Full evaluation](../benchmarks/release-020.md) · [Migration](migration-020.md)

## Candidate staging

The release branch builds with final package coordinates so the checked files can be examined before approval. Keep them in workflow artifact storage. Verify both successful push runs for the exact commit, then use a new local destination:

~~~sh
python scripts/stage_release.py --branch release/v0.2.0 --version 0.2.0 --sha COMMIT --verify-run VERIFY_RUN --node-run NODE_RUN --out release-assets
~~~

On Windows, set the target-specific Cargo rustflags to `-C link-arg=/Brepro` and `SOURCE_DATE_EPOCH` to the release commit time. CI relinks the regular Windows stable-ABI wheel and compares its bytes before staging. This check covers one operating system and toolchain.

The manifest binds each file to its GitHub artifact ID, workflow run, byte length and SHA-256. The sites preview uses these same engine sources. The production build rejects a mismatch between release, registry and browser pins.

## Review evidence

The release review rendered all nine supplied SVGs on light and dark backgrounds. Browser tests covered 1,241 module comparisons per browser across Chromium, Firefox and WebKit, plus the actual offline workspace. The portal was exercised at 390, 1024 and 1440 px and under the GitHub Pages base path. Axe-core 4.10.3 reported no violations in the selected WCAG A/AA rule set on six representative pages in desktop light and mobile dark configurations after keyboard scrolling was fixed. Keyboard-only and browser checks supplement that automated sample.

The checker for generated HTML also validates local documents, assets and section links. Of 211 distinct external targets, two historical npm HTML pages returned HTTP 403 to the automated client. Their exact versions exist in the npm registry API.

PyPI's public v0.1.1 provenance identifies GitHub repository `hsreika/VeriMath`, workflow `publish-pypi.yml` and environment `pypi`. The npm job requests OIDC under environment `npm`; the registry requires an authenticated package owner to read the active trust configuration. The Cargo publishing token is configured as a repository secret. Its expiry and validity cannot be inferred from its presence.

## After approval

1. Merge by an agreed strategy, obtain successful main push runs for the approved commit, and compare the resulting checksums and contents with the reviewed artifact set. Recheck any differences before uploading.
2. Publish from the tested commit with the existing environment-protected registry workflow. Verify clean installs from PyPI, npm and crates.io. Keep the canonical package name `verimath`.
3. Tag the approved release commit and attach the verified wheels, source distribution, crate, npm tarball, native CLIs, browser bundle, offline checker and checksums. Ship the official social image with the launch materials.
4. Update `website/published.json` in a separate change after the public downloads exist. Record the two public browser asset hashes, deploy Pages and check live version, search, all three verdicts and the offline download.
5. Update the repository social preview using the instructions in the [brand reference](branding.md). Confirm the repository homepage and package links point to the published portal.

## Ecosystem outreach drafts

**Context7 listing.** Index the public VeriMath repository and its stable runtime guides. Validate retrieval by asking how a caller distinguishes an unsupported expression from a proven difference. [Discovery instructions](adoption.md)

**Upstream integration proposal.** Offer an opt-in three-way verifier example for a reward or evaluation harness. Include a runnable example, explicit abstention policy, pinned dependency and a before/after replay of the upstream task. Request review from that project’s maintainers before suggesting a default change. [Integration examples](integrations.md)
