# Use VeriMath from Rust

The Rust library grades on CPU and supports the same prepared keys, ordered batches and source diagnostics as the Python package. From your application directory, add the crate and commit the resulting `Cargo.lock`. To install just the command-line grader, run `cargo install verimath --version 0.1.0-rc.59 --locked`. [crates.io package](https://crates.io/crates/verimath/0.1.0-rc.59)

~~~sh
cargo add verimath@=0.1.0-rc.59 --no-default-features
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

## Run the standalone CLI

The native download contains the `verimath` executable, a four-question dataset and the license notices. It runs without a Rust toolchain or Python installation. Download the archive for your machine below. The release also provides SHA-256 checksums and recorded examples. [Release files](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.58)

| Machine | RC58 archive |
| --- | --- |
| Windows x64 | [verimath-cli-0.1.0-rc.58-windows-x86_64.zip](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/verimath-cli-0.1.0-rc.58-windows-x86_64.zip) |
| Apple Silicon Mac | [verimath-cli-0.1.0-rc.58-macos-arm64.tar.gz](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/verimath-cli-0.1.0-rc.58-macos-arm64.tar.gz) |
| Linux x86-64, glibc 2.17+ | [verimath-cli-0.1.0-rc.58-linux-x86_64.tar.gz](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/verimath-cli-0.1.0-rc.58-linux-x86_64.tar.gz) |
| Linux ARM64, glibc 2.17+ | [verimath-cli-0.1.0-rc.58-linux-arm64.tar.gz](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/verimath-cli-0.1.0-rc.58-linux-arm64.tar.gz) |

In PowerShell, open the folder containing the download and run the following commands.

~~~powershell
Expand-Archive .\verimath-cli-0.1.0-rc.58-windows-x86_64.zip -DestinationPath .\verimath-cli
cd .\verimath-cli
.\verimath.exe "1/2" ".5"
.\verimath.exe batch --completion answers.jsonl
~~~

On macOS or Linux, place the matching archive in an empty folder and run these commands there.

~~~sh
tar -xzf verimath-cli-*.tar.gz
./verimath "1/2" ".5"
./verimath batch --completion answers.jsonl
~~~

The fraction prints `equivalent`. The batch writes two matches, one mismatch and one ungraded answer to standard output, plus a summary to standard error. Use `verimath explain` to inspect an individual decision. [CLI guide](cli.md) · [Download measurements and recording](../benchmarks/standalone-cli.md)

If Cargo is installed, you can also compile the CLI directly from the public release tag. Cargo puts the executable in its installation directory.

~~~sh
cargo install --git https://github.com/hsreika/VeriMath.git --tag v0.1.0-rc.58 --locked verimath
verimath "1/2" ".5"
~~~
