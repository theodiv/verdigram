//! The command line of Verdigram: it alone parses the arguments, writes
//! what callers read, and maps each failure to its exit code.

use std::env;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::process::ExitCode;

/// The name each diagnostic line opens with.
const PROGRAM: &str = env!("CARGO_BIN_NAME");

/// The line `--version` writes.
const VERSION: &str = concat!(env!("CARGO_BIN_NAME"), " ", env!("CARGO_PKG_VERSION"));

/// The text `--help` writes.
const HELP: &str = "\
Telegram message formatting checker ported from the Bot API server.

Usage: verdigram [OPTIONS]

Options:
      --help     Print help
      --version  Print version";

/// The program's exit codes, named after `sysexits.h` where one fits.
enum Exit {
    /// The program did what its arguments asked.
    Ok = 0,
    /// The program failed in a way no other code names.
    Failure = 1,
    /// The arguments are not ones the program takes.
    Usage = 2,
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        Self::from(exit as u8)
    }
}

fn main() -> ExitCode {
    let exit = match env::args_os().nth(1) {
        None => Exit::Ok,
        Some(arg) if arg == "--help" => write_line(HELP),
        Some(arg) if arg == "--version" => write_line(VERSION),
        Some(arg) => usage(&arg),
    };
    exit.into()
}

fn write_line(line: &str) -> Exit {
    let mut stdout = io::stdout().lock();
    match writeln!(stdout, "{line}") {
        Ok(()) => Exit::Ok,
        Err(_) => Exit::Failure,
    }
}

fn usage(arg: &OsStr) -> Exit {
    let mut stderr = io::stderr().lock();
    // The exit code reports the error where the diagnostic cannot be written.
    let _ = writeln!(
        stderr,
        "{PROGRAM}: error: unexpected argument '{}'",
        // The argument is escaped, so a line break or a control character in it
        // can neither forge a line nor reach the terminal.
        arg.to_string_lossy().escape_debug()
    );
    Exit::Usage
}
