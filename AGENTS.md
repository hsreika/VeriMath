# Working on VeriMath

Read [CONTRIBUTING.md](CONTRIBUTING.md) for the development commands and review gates.

- Keep the public three-way contract, domain checks, resource limits and diagnostic behavior explicit. Add a matching case, a near miss and a review case to the existing fixture or test suite.
- Update the current topic guide when support or a limitation changes. Extend a benchmark case group or a shared runner before adding a program. Each new tracked file should have a distinct consumer and a continuing maintenance purpose.
- Put exploratory data, logs, timings and temporary screenshots, videos, GIFs and terminal captures under `.tools/`. Share validation media through CI artifacts or PR attachments. A mathematical feature normally needs tests and a documentation update.
- Prefer runnable examples and the live playground. Keep only workflow-level demonstrations with ongoing user value. Host public promotional videos outside Git. A version-specific recording may accompany a future release with separate maintainer approval.
- Keep reviewed publication evidence, dataset pins, independent oracles and reproduction instructions together. Preserve immutable historical inputs and results. Check tests, packaging, CI and old documentation URLs before moving a referenced file.
- Follow the protected PR and approval procedure in the [release guide](docs/maintainers/release-engineering.md).
