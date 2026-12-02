use std::io::{self, Write};

use crate::{Config, Extraction, Verifier};

const USAGE: &str =
    "Usage: verimath [--completion] [--variable LETTER | --choices LABELS] EXPECTED ACTUAL";
const HELP: &str = "Compare two mathematical answers and print a JSON verdict.

  --completion  Read a final boxed answer from the candidate.
  --variable    Declare the single real variable (a-z, default x).
  --choices     Grade one option from the given uppercase labels, e.g. ABCD.
  --version     Print the version.

Example: verimath \"|2*x-1| <= 3\" \"-1 <= x <= 2\"
Exit 0 for equivalent, 1 for different, or 2 for an ungraded answer or invalid invocation.";

/// Run the native command for both the standalone executable and the Python entry point.
pub fn run_cli(args: &[String]) -> io::Result<u8> {
    match args {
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
        _ => {}
    }
    let Some((mut options, [expected, actual])) = args.split_last_chunk::<2>() else {
        writeln!(io::stderr().lock(), "{USAGE}")?;
        return Ok(2);
    };
    let mut mode = Extraction::Strict;
    let mut symbol = None;
    let mut choices = None;
    while !options.is_empty() {
        match options {
            [flag, rest @ ..] if flag == "--completion" && mode == Extraction::Strict => {
                mode = Extraction::Completion;
                options = rest;
            }
            [flag, name, rest @ ..]
                if flag == "--variable" && symbol.is_none() && choices.is_none() =>
            {
                let Ok(letter) = name.parse::<char>() else {
                    writeln!(
                        io::stderr().lock(),
                        "variable must be one lowercase ASCII letter"
                    )?;
                    return Ok(2);
                };
                symbol = Some(letter);
                options = rest;
            }
            [flag, labels, rest @ ..]
                if flag == "--choices" && symbol.is_none() && choices.is_none() =>
            {
                choices = Some(labels);
                options = rest;
            }
            _ => {
                writeln!(io::stderr().lock(), "{USAGE}")?;
                return Ok(2);
            }
        }
    }
    let config = Config {
        extraction: mode,
        ..Config::default()
    };
    let verifier = match choices {
        Some(labels) => Verifier::with_choices(config, labels),
        None => Verifier::with_variable(config, symbol.unwrap_or('x')),
    };
    let verifier = match verifier {
        Ok(verifier) => verifier,
        Err(message) => {
            writeln!(io::stderr().lock(), "{message}")?;
            return Ok(2);
        }
    };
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
