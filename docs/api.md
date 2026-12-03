# Public API for v0.1.0

v0.1.0 is the first stable release. The exact result of a comparison has three meanings across languages.

| Meaning | Rust | Python | JavaScript | Single-pair CLI |
| --- | --- | --- | --- | --- |
| Proven equivalent | `Some(true)` | `True` | `true` | `equivalent`, exit 0 |
| Proven different | `Some(false)` | `False` | `false` | `not_equivalent`, exit 1 |
| Needs review or failed to run | `None` | `None` | `null` | reason in `status`, exit 2 |

### Supported interfaces

| Surface | Entry points and contract |
| --- | --- |
| Rust | `verify`, `Verifier`, `Config`, `Limits`, `Rubric`, prepared keys and ordered batches. `verify_cancellable` accepts a cancellation flag. Optional `serde` serializes results. [Library guide](rust.md) |
| Python | `verify`, `Verifier`, `verify_iter`, `Prepared`, `PreparedAnswers`, `Result`, `MembershipWitness`, `VerificationError`. `verify_batch` preserves input order. Preparation can fail with a structured reference-side result. [Python guide](python.md) |
| JavaScript | Synchronous `verify`, `createVerifier`, and v0.1.0's `inspect`. CommonJS and ES modules share a Node 22+ package. Results have a typed `equivalent` field. The browser build also requires initialization. [JavaScript](node.md) · [Browser](browser.md) |
| CLI | A pair yields one JSON verdict. `batch` streams JSON Lines, `check-labels` compares expectations, and `explain` formats a diagnostic. Read the final batch summary and exit code even when some rows succeeded. [Commands and schemas](cli.md) |

### Diagnostics and limits

`status` distinguishes `inconclusive`, `parse_failure`, `unsupported_expression`, `resource_limit_exceeded`, `timeout`, `cancelled` and `internal_execution_failure`. Use the status and decision in application logic. Diagnostic prose can improve between releases. When present, an offset is a zero-based UTF-8 byte offset in the original operand. An optional witness can help explain a mathematical difference. Applications should preserve unknown statuses for review when reading newer results.

Rust and Python expose configurable input, depth, token, coefficient, polynomial degree, work and cooperative deadline limits. Consult the language guide for accepted values. JavaScript uses the engine's bounded defaults. A synchronous WebAssembly call occupies its current worker. A cooperative deadline checks elapsed time during native operations. Applications requiring external termination can use a separate worker process. [Implementation and limits](architecture.md) · [Mathematical domain](semantics.md)

### Migration

Install `verimath` from [npm](https://www.npmjs.com/package/verimath/v/0.1.0), [PyPI](https://pypi.org/project/verimath/0.1.0/) or [crates.io](https://crates.io/crates/verimath/0.1.0). Old npm RC59 installations can change their dependency and import from `verimath-node` to `verimath`. Both published versions of the legacy name carry a migration notice and pinned installs remain available. Python and Rust keep their existing names. Math-Verify callers can migrate at the boundary where they have the original answer text. [Math-Verify migration](compat.md)
