use std::any::Any;
use std::ffi::OsString;
use std::path::PathBuf;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgAction, ArgMatches, Command};
use verdigram::Method;

const ABOUT: &str = concat!(env!("CARGO_PKG_DESCRIPTION"), ".");

const USAGE: &str = concat!(
    env!("CARGO_BIN_NAME"),
    " --method <NAME> [--parse-mode <MODE>]",
    " [--entities <JSON> | --entities-file <PATH>] [PATH]\n       ",
    env!("CARGO_BIN_NAME"),
    " --pin"
);

const HELP_TEMPLATE: &str = "{about}\n\n{usage-heading} {usage}\n\n{all-args}";

// A usage error quotes no more of an argument than the library's errors quote
// of a name taken from input.
const QUOTED_CHARACTERS: usize = 32;

const PATH: &str = "PATH";
const METHOD: &str = "method";
const PARSE_MODE: &str = "parse-mode";
const ENTITIES: &str = "entities";
const ENTITIES_FILE: &str = "entities-file";
const PIN: &str = "pin";
const HELP: &str = "help";
const VERSION: &str = "version";

const STDIN: &str = "-";

pub(crate) enum Task {
    Help,
    Version,
    Pin,
    Check {
        method: Method,
        input: Input,
        parse_mode: Vec<u8>,
        entities: Option<Entities>,
    },
}

pub(crate) enum Input {
    Stdin,
    File(PathBuf),
}

impl Input {
    /// Returns the input `path` names, `-` naming the standard input.
    fn at(path: PathBuf) -> Self {
        if path.as_os_str() == STDIN {
            Self::Stdin
        } else {
            Self::File(path)
        }
    }
}

pub(crate) enum Entities {
    /// The bytes `--entities` gives.
    Given(Vec<u8>),
    /// The input `--entities-file` names.
    Read(Input),
}

pub(crate) enum Error {
    /// Arguments the program does not take, in clap's form, each argument it
    /// quotes cut and escaped, so the text goes to a terminal as it is.
    Usage(String),
    /// A read of an argument that the argument's definition does not allow.
    Definition(String),
}

pub(crate) fn help() -> String {
    command().render_help().to_string()
}

/// Returns what `args`, the program's name first, ask the program to do.
pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Task, Error> {
    let matches = command()
        .try_get_matches_from(args)
        .map_err(|error| Error::Usage(escaped(error).render().to_string()))?;

    if flag(&matches, HELP)? {
        return Ok(Task::Help);
    }
    if flag(&matches, VERSION)? {
        return Ok(Task::Version);
    }
    if flag(&matches, PIN)? {
        return Ok(Task::Pin);
    }

    let input = one::<PathBuf>(&matches, PATH)?.map_or(Input::Stdin, Input::at);
    let parse_mode = one::<OsString>(&matches, PARSE_MODE)?
        .map(OsString::into_encoded_bytes)
        .unwrap_or_default();
    let entities = match (
        one::<OsString>(&matches, ENTITIES)?,
        one::<PathBuf>(&matches, ENTITIES_FILE)?,
    ) {
        // A lone dash is no JSON array, which the server would ignore, so it
        // can only mean the standard input.
        (Some(json), _) if json == STDIN => {
            return Err(usage(
                ErrorKind::InvalidValue,
                "--entities takes the entities' JSON, not -; \
                 --entities-file - reads them from the standard input",
            ));
        }
        (Some(json), _) => Some(Entities::Given(json.into_encoded_bytes())),
        (None, Some(path)) => Some(Entities::Read(Input::at(path))),
        (None, None) => None,
    };
    if matches!(input, Input::Stdin) && matches!(entities, Some(Entities::Read(Input::Stdin))) {
        return Err(usage(
            ErrorKind::ArgumentConflict,
            "the field and --entities-file - cannot both read the standard input; \
             give the field's PATH",
        ));
    }

    match one::<Method>(&matches, METHOD)? {
        Some(method) => Ok(Task::Check {
            method,
            input,
            parse_mode,
            entities,
        }),
        None => Err(Error::Definition(format!("cannot read {}", named(METHOD)))),
    }
}

/// Returns `text` as a diagnostic shows an argument: each control, line
/// separating, or bidirectional formatting character escaped, so the argument
/// can neither forge a line nor reach or reorder the terminal, and every other
/// character as given.
pub(crate) fn shown(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() || separates_or_reorders(c) {
            shown.extend(c.escape_debug());
        } else {
            shown.push(c);
        }
    }
    shown
}

fn separates_or_reorders(c: char) -> bool {
    matches!(
        c,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

fn named(id: &str) -> String {
    if id == PATH {
        PATH.to_owned()
    } else {
        format!("--{id}")
    }
}

fn command() -> Command {
    Command::new(env!("CARGO_BIN_NAME"))
        .about(ABOUT)
        .override_usage(USAGE)
        .help_template(HELP_TEMPLATE)
        // clap's own help and version act as soon as clap reads them, before it
        // checks the arguments after them, so flags the program takes alone
        // stand in for them.
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(
            Arg::new(PATH)
                .value_name(PATH)
                .value_parser(clap::value_parser!(PathBuf))
                .help("The file that holds the field; - or no PATH reads the standard input"),
        )
        .arg(
            Arg::new(METHOD)
                .short('m')
                .long(METHOD)
                .value_name("NAME")
                .value_parser(|name: &str| name.parse::<Method>())
                .required_unless_present_any([PIN, HELP, VERSION])
                .help("The Bot API method whose field to check, such as sendMessage"),
        )
        .arg(
            Arg::new(PARSE_MODE)
                .short('p')
                .long(PARSE_MODE)
                .value_name("MODE")
                .value_parser(clap::value_parser!(OsString))
                .help("The field's parse mode: HTML, MarkdownV2, or Markdown"),
        )
        .arg(
            Arg::new(ENTITIES)
                .short('e')
                .long(ENTITIES)
                .value_name("JSON")
                .value_parser(clap::value_parser!(OsString))
                .conflicts_with(ENTITIES_FILE)
                .help("The JSON array of the field's entities, such as sendMessage's entities"),
        )
        .arg(
            Arg::new(ENTITIES_FILE)
                .short('F')
                .long(ENTITIES_FILE)
                .value_name(PATH)
                .value_parser(clap::value_parser!(PathBuf))
                .help("The file that holds the field's entities; - reads the standard input"),
        )
        .arg(alone(
            PIN,
            'P',
            "Print the releases and commits of the pinned server",
        ))
        .arg(alone(HELP, 'h', "Print help"))
        .arg(alone(VERSION, 'V', "Print version"))
}

fn alone(id: &'static str, short: char, help: &'static str) -> Arg {
    Arg::new(id)
        .short(short)
        .long(id)
        .action(ArgAction::SetTrue)
        .exclusive(true)
        .help(help)
}

fn flag(matches: &ArgMatches, id: &'static str) -> Result<bool, Error> {
    Ok(one::<bool>(matches, id)? == Some(true))
}

fn one<T: Any + Clone + Send + Sync + 'static>(
    matches: &ArgMatches,
    id: &'static str,
) -> Result<Option<T>, Error> {
    matches
        .try_get_one::<T>(id)
        .map(Option::<&T>::cloned)
        // clap ends its reason with a line feed, which the report writes.
        .map_err(|reason| {
            Error::Definition(format!(
                "cannot read {}: {}",
                named(id),
                reason.to_string().trim_end()
            ))
        })
}

fn usage(kind: ErrorKind, message: &str) -> Error {
    Error::Usage(command().error(kind, message).render().to_string())
}

/// Returns `error` with each string it quotes cut and escaped, and its tips
/// gone.
fn escaped(mut error: clap::Error) -> clap::Error {
    // Every context, so one a later clap adds is escaped too, but the usage
    // lines, which the definition writes.
    let context: Vec<(ContextKind, ContextValue)> = error
        .context()
        .filter(|&(kind, _)| kind != ContextKind::Usage)
        .map(|(kind, value)| (kind, escaped_value(value)))
        .collect();
    for (kind, value) in context {
        error.insert(kind, value);
    }
    error
}

fn escaped_value(value: &ContextValue) -> ContextValue {
    match value {
        ContextValue::String(text) => ContextValue::String(quoted(text)),
        ContextValue::Strings(texts) => {
            ContextValue::Strings(texts.iter().map(|text| quoted(text)).collect())
        }
        // A styled context holds a tip, which quotes an argument whole inside its
        // own text.
        ContextValue::StyledStr(_) | ContextValue::StyledStrs(_) => ContextValue::None,
        value => value.clone(),
    }
}

fn quoted(text: &str) -> String {
    shown(&text.chars().take(QUOTED_CHARACTERS).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_definition_passes_clap_s_own_checks() {
        command().debug_assert();
    }
}
