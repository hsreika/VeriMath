# Use VeriMath from Rust

The Rust library grades on CPU and supports the same prepared keys, ordered batches and source diagnostics as the Python package. Add the Git dependency from your application directory. This command selects the public RC33 tag. Commit your application’s `Cargo.lock` to keep the resolved revision and dependencies.

~~~sh
cargo add verimath --git https://github.com/hsreika/VeriMath.git --tag v0.1.0-rc.33 --no-default-features
~~~

Copy this into `src/main.rs` and run `cargo run --locked`.

~~~rust
use std::error::Error;
use verimath::{Config, Extraction, Verifier};

fn main() -> Result<(), Box<dyn Error>> {
    let grader = Verifier::new(Config {
        extraction: Extraction::Completion,
        workers: 2,
        ..Config::default()
    })?;
    let key = grader.prepare("(x+1)^2")?;
    let answer = key.verify(r"Final answer: \boxed{x^2+2x+1}");
    assert_eq!(answer.equivalent(), Some(true));

    let results = grader.verify_batch(&[("1/2", ".5"), ("2", "3"), ("1", "x/x")])?;
    for result in results {
        println!("{result}");
    }
    Ok(())
}
~~~

The batch prints an `equivalent`, a `not_equivalent` and an `unsupported_expression` verdict in input order. Use `Verdict::equivalent()` when the caller needs `Some(true)`, `Some(false)` or `None`. A failed reference preparation or rejected batch returns a structured `Verdict` in `Err`. The `?` operator can propagate it through a standard Rust error type. Call `verdict.explain(Some(key), Some(submission))` to display the source location when available.

## Cargo features

| Dependency configuration | What it includes |
| --- | --- |
| `default-features = false` | Exact grading, parallel batches, cancellation and diagnostics |
| `default-features = false, features = ["serde"]` | Also implements `serde::Serialize` for `Status`, `Verdict` and `MembershipWitness` |
| Default features | Also builds the JSON command-line interface when installing the binary |

These feature choices and standard error conversions are available from RC24. Use `cargo doc -p verimath --open` in your application to browse the API locally. [Cargo features](https://doc.rust-lang.org/cargo/reference/features.html)
