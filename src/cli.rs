use std::fs::File;
use std::io::{self, BufReader, Write};

use crate::{AnswerType, Config, Domain, Extraction, Verifier};

mod jsonl;

const USAGE: &str =
    "Usage: verimath [--completion | --final-line] [[--variable LETTER] [--answer-type TYPE] | --choices LABELS] EXPECTED ACTUAL
       verimath batch [--completion | --final-line] [[--variable LETTER] [--answer-type TYPE] | --choices LABELS] [FILE|-]";
const HELP: &str = "Compare mathematical answers and print JSON verdicts.

  --completion  Read a final boxed or declared answer from the candidate.
  --final-line  Require a final line starting with 'Final answer:'.
  --variable    Declare the single real variable (a-z, default x).
  --answer-type  Interpret mathematical answers as auto, interval, tuple or set.
  --choices     Grade one option from the given uppercase labels, e.g. ABCD.
  --version     Print the version.

Example: verimath \"|2*x-1| <= 3\" \"-1 <= x <= 2\"
Exit 0 for equivalent, 1 for different, or 2 for an ungraded answer or invalid invocation.
Run 'verimath batch --help' to grade a JSON Lines file or pipe.";
const BATCH_HELP: &str =
    "Usage: verimath batch [--completion | --final-line] [[--variable LETTER] [--answer-type TYPE] | --choices LABELS] [FILE|-]

Read one JSON object per line from FILE or standard input. Each object must have
string fields expected and actual. Optional fields are id (string or integer),
completion (boolean) or extraction (strict, completion, final_line), and either
math fields (variable, answer_type) or choices. Row settings override flags.

Write one ordered JSON object per input line to stdout, with line, optional id,
and either result or error. A final JSON summary goes to stderr.
Exit 0 when processing completes, including mathematical mismatches and abstentions.
Exit 2 for a malformed record, resource or execution failure, or I/O error.";

#[derive(Clone, Copy, PartialEq, Eq)]
struct Settings {
    domain: Domain,
    extraction: Extraction,
}

impl Settings {
    fn verifier(self) -> Verifier {
        Verifier::build(
            Config {
                extraction: self.extraction,
                ..Config::default()
            },
            self.domain,
        )
        .expect("validated domain and default limits")
    }
}

fn options(mut args: &[String]) -> Result<(Settings, &[String]), &'static str> {
    let mut extraction = Extraction::Strict;
    let (mut variable, mut choices, mut answer_type) = (None, None, None);
    while let Some((flag, rest)) = args.split_first() {
        match flag.as_str() {
            "--" => {
                args = rest;
                break;
            }
            "--completion" if extraction == Extraction::Strict => {
                extraction = Extraction::Completion;
                args = rest;
            }
            "--final-line" if extraction == Extraction::Strict => {
                extraction = Extraction::FinalLine;
                args = rest;
            }
            "--variable" | "--choices" | "--answer-type" => {
                let (value, tail) = rest.split_first().ok_or(USAGE)?;
                match flag.as_str() {
                    "--variable" if variable.is_none() => {
                        variable = Some(
                            value
                                .parse()
                                .map_err(|_| "variable must be one lowercase ASCII letter")?,
                        )
                    }
                    "--choices" if choices.is_none() => choices = Some(value.as_str()),
                    "--answer-type" if answer_type.is_none() => answer_type = Some(value.as_str()),
                    _ => return Err(USAGE),
                }
                args = tail;
            }
            _ if flag.starts_with("--") => return Err(USAGE),
            _ => break,
        }
    }
    Ok((
        Settings {
            extraction,
            domain: Domain::Math('x', AnswerType::Auto).with_options(
                variable,
                choices,
                answer_type,
            )?,
        },
        args,
    ))
}

fn invalid(message: &str) -> io::Result<u8> {
    writeln!(io::stderr().lock(), "{message}")?;
    Ok(2)
}

fn batch(args: &[String]) -> io::Result<u8> {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        writeln!(io::stdout().lock(), "{BATCH_HELP}")?;
        return Ok(0);
    }
    let (settings, paths) = match options(args) {
        Ok(v) => v,
        Err(message) => return invalid(message),
    };
    let mut out = io::stdout().lock();
    let summary = match paths {
        [] => jsonl::grade(io::stdin().lock(), &mut out, settings)?,
        [path] if path == "-" => jsonl::grade(io::stdin().lock(), &mut out, settings)?,
        [path] => {
            let file = match File::open(path) {
                Ok(f) => f,
                Err(e) => return invalid(&format!("could not open {path:?}: {e}")),
            };
            jsonl::grade(BufReader::new(file), &mut out, settings)?
        }
        _ => return invalid(USAGE),
    };
    let mut err = io::stderr().lock();
    serde_json::to_writer(&mut err, &summary)?;
    writeln!(err)?;
    Ok(summary.exit_code())
}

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
        [cmd, rest @ ..] if cmd == "batch" => {
            return match batch(rest) {
                Ok(code) => Ok(code),
                Err(e) => invalid(&format!("batch I/O error: {e}")),
            };
        }
        _ => {}
    }
    let Some((flags, [expected, actual])) = args.split_last_chunk::<2>() else {
        return invalid(USAGE);
    };
    let settings = match options(flags) {
        Ok((settings, [])) => settings,
        Ok(_) => return invalid(USAGE),
        Err(message) => return invalid(message),
    };
    let result = settings.verifier().verify(expected, actual);
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &result)?;
    writeln!(out)?;
    Ok(match result.equivalent() {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    })
}
