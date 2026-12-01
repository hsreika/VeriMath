use std::process::ExitCode;
use verimath::{Config, Extraction, Verifier};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if matches!(args.as_slice(), [flag] if flag == "--help" || flag == "-h") {
        println!(
            "verimath [--completion] EXPECTED ACTUAL\nEmits a JSON verdict. Exit 0 equivalent, 1 different, 2 undecided or invalid invocation."
        );
        return ExitCode::SUCCESS;
    }
    let (mode, expected, actual) = match args.as_slice() {
        [a, b] => (Extraction::Strict, a, b),
        [flag, a, b] if flag == "--completion" => (Extraction::Completion, a, b),
        _ => {
            eprintln!("Usage: verimath [--completion] EXPECTED ACTUAL");
            return ExitCode::from(2);
        }
    };
    let verifier = Verifier::new(Config {
        extraction: mode,
        ..Config::default()
    })
    .expect("valid config");
    let result = verifier.verify(expected, actual);
    println!(
        "{}",
        serde_json::to_string(&result).expect("serializable verdict")
    );
    ExitCode::from(match result.equivalent() {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    })
}
