use std::{io, process::ExitCode};

fn main() -> io::Result<ExitCode> {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string())
        .collect::<Result<Vec<_>, _>>();
    let Ok(args) = args else {
        eprintln!("VeriMath arguments must be valid Unicode.");
        return Ok(ExitCode::from(2));
    };
    verimath::run_cli(&args).map(ExitCode::from)
}
