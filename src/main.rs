//! The command line of Verdigram: it alone reads the input, writes what
//! callers read, and maps each outcome to its exit code.

mod cli;

use std::env;
use std::fmt;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::ExitCode;

use verdigram::{Method, PIN, Request, Verdict, check};

use crate::cli::arguments::{self, Entities, Input, Task, shown};
use crate::cli::output::{pin_line, verdict_line};

const PROGRAM: &str = env!("CARGO_BIN_NAME");

const VERSION: &str = concat!(env!("CARGO_BIN_NAME"), " ", env!("CARGO_PKG_VERSION"));

// The server refuses a field past its cap before it reads the field's bytes,
// so the byte past the cap decides the verdict of any longer field
// (telegram-bot-api/Client.cpp, Client::get_formatted_text()).
const FIELD_READ_LIMIT: u64 = (1 << 15) + 1;

// The server's HTTP layer refuses a request whose parameters pass this cap, so
// no verdict covers larger entities
// (tdnet/td/net/HttpReader.h, HttpReader::MAX_TOTAL_PARAMETERS_LENGTH).
const ENTITIES_CAP: u64 = 1 << 20;

enum Exit {
    Ok = 0,
    Failure = 1,
    Usage = 2,
    Refused = 65,
    NoInput = 66,
    Io = 74,
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        Self::from(exit as u8)
    }
}

fn main() -> ExitCode {
    let exit = match arguments::parse(env::args_os()) {
        Ok(task) => run(task),
        Err(arguments::Error::Usage(text)) => {
            write_diagnostic(&text);
            Exit::Usage
        }
        Err(arguments::Error::Definition(message)) => {
            report(format_args!("{message}"));
            Exit::Failure
        }
    };
    exit.into()
}

fn run(task: Task) -> Exit {
    match task {
        Task::Help => write_line(arguments::help().trim_end()),
        Task::Version => write_line(VERSION),
        Task::Pin => write_line(&pin_line(&PIN)),
        Task::Check {
            method,
            input,
            parse_mode,
            entities,
        } => check_field(method, &input, &parse_mode, entities),
    }
}

fn check_field(
    method: Method,
    input: &Input,
    parse_mode: &[u8],
    entities: Option<Entities>,
) -> Exit {
    let field = match read(input, FIELD_READ_LIMIT) {
        Ok(field) => field,
        Err(exit) => return exit,
    };
    let entities = match read_entities(entities) {
        Ok(entities) => entities,
        Err(exit) => return exit,
    };

    let verdict = check(
        &Request::new(method, &field)
            .parse_mode(parse_mode)
            .entities(&entities),
    );
    match (write_line(&verdict_line(&verdict)), verdict) {
        (Exit::Ok, Verdict::Refused(_)) => Exit::Refused,
        (exit, Verdict::Accepted(_) | Verdict::Refused(_)) => exit,
    }
}

fn read_entities(entities: Option<Entities>) -> Result<Vec<u8>, Exit> {
    let entities = match entities {
        None => return Ok(Vec::new()),
        Some(Entities::Given(entities)) => entities,
        Some(Entities::Read(input)) => read(&input, ENTITIES_CAP + 1)?,
    };
    if u64::try_from(entities.len()).unwrap_or(u64::MAX) > ENTITIES_CAP {
        report(format_args!(
            "the entities pass {ENTITIES_CAP} bytes, the server's cap on a request's parameters"
        ));
        return Err(Exit::Failure);
    }
    Ok(entities)
}

fn read(input: &Input, limit: u64) -> Result<Vec<u8>, Exit> {
    let mut bytes = Vec::new();
    match input {
        Input::Stdin => {
            let read = io::stdin().lock().take(limit).read_to_end(&mut bytes);
            read.map_err(|error| {
                report(format_args!("cannot read the standard input: {error}"));
                Exit::Io
            })?;
        }
        Input::File(path) => {
            let path_shown = shown(&path.to_string_lossy());
            let file = File::open(path).map_err(|error| {
                report(format_args!("cannot open '{path_shown}': {error}"));
                Exit::NoInput
            })?;
            let read = file.take(limit).read_to_end(&mut bytes);
            read.map_err(|error| {
                report(format_args!("cannot read '{path_shown}': {error}"));
                Exit::Io
            })?;
        }
    }
    Ok(bytes)
}

fn write_line(line: &str) -> Exit {
    let mut stdout = io::stdout().lock();
    match writeln!(stdout, "{line}").and_then(|()| stdout.flush()) {
        Ok(()) => Exit::Ok,
        Err(error) => {
            report(format_args!("cannot write the output: {error}"));
            Exit::Io
        }
    }
}

fn report(message: fmt::Arguments<'_>) {
    write_diagnostic(&format!("{PROGRAM}: error: {message}\n"));
}

fn write_diagnostic(text: &str) {
    let mut stderr = io::stderr().lock();
    // The exit code reports the error where the diagnostic cannot be written.
    let _ = stderr.write_all(text.as_bytes());
}
