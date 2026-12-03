# VeriMath

Compare mathematical answers with exact arithmetic in Rust. Prepare an answer key once and reuse it across submissions. Each verdict carries a status and diagnostic.

```sh
cargo add verimath@=0.1.0 --no-default-features
```

```rust
use verimath::{Config, Verifier};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let grader = Verifier::new(Config::default())?;
    let key = grader.prepare("1/2")?;
    assert_eq!(key.verify("0.5").equivalent(), Some(true));
    assert_eq!(key.verify("0.6").equivalent(), Some(false));
    Ok(())
}
```

An undecided comparison returns `None` from `equivalent()`. Inspect the verdict before assigning a score. For the command-line grader, run `cargo install verimath --version 0.1.0 --locked`. [Rust guide](https://hsreika.github.io/VeriMath/docs/rust.html) · [Supported mathematics](https://hsreika.github.io/VeriMath/docs/semantics.html) · [Benchmarks](https://hsreika.github.io/VeriMath/benchmarks/stable.html)
