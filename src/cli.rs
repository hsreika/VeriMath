use std::io::{self, Write};

use crate::{Config, Extraction, Verifier};

const USAGE: &str = "Usage: verimath [--completion] EXPECTED ACTUAL";
const HELP: &str = "Compare two mathematical answers and print a JSON verdict.

  --completion  Read a final boxed answer from the candidate.
  --version     Print the version.

Example: verimath \"|2*x-1| <= 3\" \"-1 <= x <= 2\"
Exit 0 for equivalent, 1 for different, or 2 for an ungraded answer or invalid invocation.";

/// Run the native command for both the standalone executable and the Python entry point.
pub fn run_cli(args: &[String]) -> io::Result<u8> {
    let (mode, expected, actual) = match args {
        [flag] if flag == "--help" || flag == "-h" => {
            writeln!(io::stdout().lock(), "{USAGE}\n\n{HELP}")?;
            return Ok(0);
        }
        [flag] if flag == "--version" => {
            writeln!(
                io::stdout().lock(),
                "verimath {}",
                env!("CARGO_PKG_VERSION")
            )?;
            return Ok(0);
        }
        [a, b] => (Extraction::Strict, a, b),
        [flag, a, b] if flag == "--completion" => (Extraction::Completion, a, b),
        _ => {
            writeln!(io::stderr().lock(), "{USAGE}")?;
            return Ok(2);
        }
    };
    let verifier = Verifier::new(Config {
        extraction: mode,
        ..Config::default()
    })
    .expect("valid default configuration");
    let result = verifier.verify(expected, actual);
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &result)?;
    writeln!(out)?;
    Ok(match result.equivalent() {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    })
}
