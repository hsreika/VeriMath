use std::fs::File;
use std::io::{self, BufReader, Write};

use crate::MAX_WORKERS;

use crate::{Config, Domain, Extraction, Rubric, Verifier};

mod jsonl;

const USAGE: &str =
    "Usage: verimath [--completion | --final-line | --gsm8k] [[--variable LETTER] [--answer-type TYPE] | --choices LABELS | --variables NAMES | --assignments FIELDS | --unit UNIT [--require-unit] [--abs-tol DECIMAL] [--answer-type mixed_number] | --abs-tol DECIMAL [--answer-type mixed_number]] EXPECTED ACTUAL
       verimath explain [OPTIONS] EXPECTED ACTUAL\n       verimath explain --line N [OPTIONS] [FILE|-]\n       verimath batch [--workers N] [--review] [OPTIONS] [FILE|-]\n       verimath check-labels [OPTIONS] [FILE|-]";
const HELP: &str = "Compare mathematical answers and print JSON verdicts.

  --completion  Read a final boxed or declared answer from the candidate.
  --final-line  Require a final line starting with 'Final answer:'.
  --gsm8k       Read a numeric GSM8K submission and a plain or marked key.\n  --variable    Declare the single real variable (a-z or a Greek letter, default x).
  --answer-type  Interpret mathematical answers as auto, complex, count, interval, linear_factorization, matrix, mixed_number, periodic, ratio, rational_function, tuple, tuple_set or set.
  --variables    Compare polynomials in named real variables (for example x,y).
  --assignments  Require every named field exactly once (for example width,height).
  --require-unit  Require an explicit unit on the submitted quantity.\n  --unit        Convert quantities to the question's unit (e.g. min, cm, percent, ratio).\n  --abs-tol     Grade real constants within a nonnegative absolute error bound.\n  --choices     Grade one option from the given uppercase labels, e.g. ABCD.
  --version     Print the version.

Example: verimath \"|2*x-1| <= 3\" \"-1 <= x <= 2\"
Exit 0 for equivalent, 1 for different, or 2 for an ungraded answer or invalid invocation.
Run 'verimath explain --help' to inspect a verdict, 'verimath batch --help' to grade a dataset,
or 'verimath check-labels --help' to compare grades with independent correctness labels.";
const BATCH_HELP: &str =
    "Usage: verimath batch [--workers N] [--review] [--completion | --final-line | --gsm8k] [[--variable LETTER] [--answer-type TYPE] | --choices LABELS | --variables NAMES | --assignments FIELDS | --unit UNIT [--require-unit] [--abs-tol DECIMAL] [--answer-type mixed_number] | --abs-tol DECIMAL [--answer-type mixed_number]] [FILE|-]

Read one JSON object per line from FILE or standard input. Required fields are expected and actual.
Use a string or an array of 1 to 64 keys for expected and a string for actual. Optional fields are id (string or integer),
completion (boolean) or extraction (strict, completion, final_line, gsm8k), and either
math fields (variable, answer_type), choices, variables (comma-separated polynomial names), assignments (comma-separated field names), or numeric fields (unit and abs_tol as strings,\nrequire_unit as a boolean). Numeric settings also accept answer_type mixed_number. Row settings override flags.

Write one ordered JSON object per input line to stdout, with line, optional id,
and either result or error. Graded arrays also report the one-based reference_index.
A final JSON summary goes to stderr.
Use --workers N (1-16, default 1) to decode and grade buffered rows in parallel.
Use --review to list reasons for differences, abstentions and row errors, with up to three line numbers each.
Exit 0 when processing completes, including mathematical mismatches and abstentions.
Exit 2 for a malformed record, resource or execution failure, or I/O error.";

#[derive(Clone, PartialEq, Eq)]
struct Settings {
    domain: Domain,
    extraction: Extraction,
}

impl Settings {
    fn verifier(&self) -> Verifier {
        Verifier::build(
            Config {
                extraction: self.extraction,
                ..Config::default()
            },
            self.domain.clone(),
        )
        .expect("validated domain and default limits")
    }
}

#[derive(Default, PartialEq, Eq)]
struct Detail {
    review: bool,
    workers: Option<usize>,
    line: Option<u64>,
}

fn options(mut args: &[String]) -> Result<(Settings, Detail, &[String]), &'static str> {
    let mut detail = Detail::default();
    let mut require_unit = None;
    let mut assignments = None;
    let mut variables = None;
    let mut extraction = Extraction::Strict;
    let (mut variable, mut choices, mut answer_type, mut abs_tol, mut unit) =
        (None, None, None, None, None);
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
            "--gsm8k" if extraction == Extraction::Strict => {
                extraction = Extraction::Gsm8k;
                args = rest;
            }
            "--require-unit" if require_unit.is_none() => {
                require_unit = Some(true);
                args = rest;
            }
            "--review" if !detail.review => {
                detail.review = true;
                args = rest;
            }
            "--workers" if detail.workers.is_none() => {
                let (value, tail) = rest
                    .split_first()
                    .ok_or("--workers requires 1 to 16 workers")?;
                detail.workers = Some(
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=MAX_WORKERS).contains(n))
                        .ok_or("--workers requires 1 to 16 workers")?,
                );
                args = tail;
            }
            "--line" if detail.line.is_none() => {
                let (value, tail) = rest
                    .split_first()
                    .ok_or("--line requires a positive line number")?;
                detail.line = Some(
                    value
                        .parse::<u64>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("--line requires a positive line number")?,
                );
                args = tail;
            }
            "--variable" | "--choices" | "--answer-type" | "--abs-tol" | "--unit"
            | "--assignments" | "--variables" => {
                let (value, tail) = rest.split_first().ok_or(USAGE)?;
                match flag.as_str() {
                    "--variable" if variable.is_none() => {
                        variable = Some(
                            value
                                .parse()
                                .map_err(|_| "variable must be a single letter")?,
                        )
                    }
                    "--choices" if choices.is_none() => choices = Some(value.as_str()),
                    "--variables" if variables.is_none() => variables = Some(value.as_str()),
                    "--assignments" if assignments.is_none() => assignments = Some(value.as_str()),
                    "--unit" if unit.is_none() => unit = Some(value.as_str()),
                    "--abs-tol" if abs_tol.is_none() => abs_tol = Some(value.as_str()),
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
            domain: Domain::DEFAULT.with_options(
                Rubric {
                    variable,
                    choices,
                    answer_type,
                    abs_tol,
                    unit,
                    require_unit,
                },
                assignments,
                variables,
            )?,
        },
        detail,
        args,
    ))
}

fn invalid(message: &str) -> io::Result<u8> {
    writeln!(io::stderr().lock(), "{message}")?;
    Ok(2)
}

const LABEL_HELP: &str = "Usage: verimath check-labels [OPTIONS] [FILE|-]

Check a grader against reviewed answers before using it for evaluation or training.
Use the batch JSONL format and add one label per row: is_correct (true or false),
or expected_decision (equivalent, not_equivalent or review).
Options: --completion, --final-line, --gsm8k, --variable LETTER, --choices LABELS, --variables NAMES, --assignments FIELDS,
--answer-type TYPE, --unit UNIT, --require-unit and --abs-tol DECIMAL. Row settings override flags.
Write disagreements and errors to stdout with physical line numbers.
Write the final JSON counts to stderr. Absent categories have zero rows.
Exit 0 when every label is reproduced, 1 for a disagreement,
or 2 for empty input, an invalid row or key, or an execution or I/O failure.";

fn dataset(args: &[String], check_labels: bool) -> io::Result<u8> {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        writeln!(
            io::stdout().lock(),
            "{}",
            if check_labels { LABEL_HELP } else { BATCH_HELP }
        )?;
        return Ok(0);
    }
    let (settings, detail, paths) = match options(args) {
        Ok((_, Detail { line: Some(_), .. }, _)) => {
            return invalid("--line is available with verimath explain");
        }
        Ok(options) => options,
        Err(message) => return invalid(message),
    };
    let workers = detail.workers.unwrap_or(1);
    let review = detail.review;
    if check_labels && (review || detail.workers.is_some()) {
        return invalid("--review and --workers are available with verimath batch");
    }
    let mut out = io::stdout().lock();
    let path = match paths {
        [] => "-",
        [path] => path.as_str(),
        _ => return invalid(USAGE),
    };
    let input: Box<dyn io::Read> = if path == "-" {
        Box::new(io::stdin().lock())
    } else {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(e) => return invalid(&format!("could not open {path:?}: {e}")),
        };
        Box::new(file)
    };
    let (code, report) = if check_labels {
        let summary = jsonl::check_labels(input, &mut out, &settings)?;
        (summary.exit_code(), serde_json::to_string(&summary)?)
    } else {
        let summary = jsonl::grade_input(input, &mut out, settings, review, workers)?;
        let report = if review {
            serde_json::to_string_pretty(&summary)?
        } else {
            serde_json::to_string(&summary)?
        };
        (summary.exit_code(), report)
    };
    writeln!(io::stderr().lock(), "{report}")?;
    Ok(code)
}

fn exit_code(result: &crate::Verdict) -> u8 {
    match result.equivalent() {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    }
}

const EXPLAIN_HELP: &str = "Usage: verimath explain [OPTIONS] EXPECTED ACTUAL
       verimath explain --line N [OPTIONS] [FILE|-]

Display the verdict and the relevant source excerpt when a location is available.
Use --line to read a one-based physical line from the original JSON Lines input.
Omit FILE or use - to read from stdin. Row settings override command options.
Options: --completion, --final-line, --answer-type TYPE, --variable LETTER, --choices LABELS, --variables NAMES, --assignments FIELDS, --abs-tol DECIMAL, --unit UNIT, --require-unit.
Exit 0 for a match, 1 for a mismatch and 2 for an ungraded result or an error.";

fn write_inspection(
    out: &mut impl Write,
    verifier: &Verifier,
    expected: &str,
    actual: &str,
) -> io::Result<u8> {
    let (verdict, witness) = verifier.inspect(expected, actual);
    write_diagnostic(out, &verdict, expected, actual, witness)
}

fn write_diagnostic(
    out: &mut impl Write,
    verdict: &crate::Verdict,
    expected: &str,
    actual: &str,
    witness: Option<crate::MembershipWitness>,
) -> io::Result<u8> {
    writeln!(out, "{}", verdict.explain(Some(expected), Some(actual)))?;
    if let Some(point) = witness {
        writeln!(out, "  {point}")?;
    }
    Ok(exit_code(verdict))
}

fn explain(args: &[String]) -> io::Result<u8> {
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        writeln!(io::stdout().lock(), "{EXPLAIN_HELP}")?;
        return Ok(0);
    }
    let (settings, detail, rest) = match options(args) {
        Ok((_, d, _)) if d.review => return invalid("--review is available with verimath batch"),
        Ok((_, d, _)) if d.workers.is_some() => {
            return invalid("--workers is available with verimath batch");
        }
        Ok(options) => options,
        Err(message) => return invalid(message),
    };
    let mut out = io::stdout().lock();
    if let Some(n) = detail.line {
        return match rest {
            [] => jsonl::explain_line(io::stdin().lock(), &mut out, n, settings),
            [path] if path == "-" => jsonl::explain_line(io::stdin().lock(), &mut out, n, settings),
            [path] => match File::open(path) {
                Ok(f) => jsonl::explain_line(BufReader::new(f), &mut out, n, settings),
                Err(e) => invalid(&format!("could not open {path:?}: {e}")),
            },
            _ => invalid(EXPLAIN_HELP),
        };
    }
    let [expected, actual] = rest else {
        return invalid(EXPLAIN_HELP);
    };
    write_inspection(&mut out, &settings.verifier(), expected, actual)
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
        [cmd, rest @ ..] if matches!(cmd.as_str(), "explain" | "batch" | "check-labels") => {
            let outcome = if cmd == "explain" {
                explain(rest)
            } else {
                dataset(rest, cmd == "check-labels")
            };
            return outcome.or_else(|e| invalid(&format!("{cmd} I/O error: {e}")));
        }
        _ => {}
    }
    let Some((flags, [expected, actual])) = args.split_last_chunk::<2>() else {
        return invalid(USAGE);
    };
    let settings = match options(flags) {
        Ok((settings, detail, [])) if detail == Detail::default() => settings,
        Ok(_) => return invalid(USAGE),
        Err(message) => return invalid(message),
    };
    let result = settings.verifier().verify(expected, actual);
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &result)?;
    writeln!(out)?;
    Ok(exit_code(&result))
}
