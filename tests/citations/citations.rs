use std::collections::HashMap;
use std::error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::declarations::{Declarations, Missing, Name, find_from, name, quoted_end};

const BOT_API_PREFIX: &str = "telegram-bot-api/";

/// Each project a ported module's header can name, with its folder in the
/// checkout and the constant that pins it.
const PROJECTS: [(&str, &str, &str); 2] = [
    ("telegram-bot-api", "", "BOT_API_COMMIT"),
    ("TDLib", "td", "TDLIB_COMMIT"),
];

const EXTENSIONS: [&str; 6] = [".cpp", ".cc", ".c", ".h", ".hpp", ".tl"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Citation {
    /// The line of the comment the citation starts on, counted from 1.
    pub(crate) line: usize,
    pub(crate) path: String,
    pub(crate) cited: Cited,
}

impl fmt::Display for Citation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.cited {
            Cited::File { project, constant } => {
                write!(f, "{} of {project} at the commit in {constant}", self.path)
            }
            Cited::Name(name) => write!(f, "{}, {name}", self.path),
            Cited::Unreadable(text) => f.write_str(text),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Cited {
    File {
        project: String,
        constant: String,
    },
    Name(Name),
    /// Nothing that reads as a name, after a path that reads as one: the
    /// citation's whole text.
    Unreadable(String),
}

#[derive(Debug)]
pub(crate) enum Error {
    Io { path: PathBuf, source: io::Error },
    NoFile,
    NoOverload,
    NoName,
    NoProject,
    NotInFunction,
    Unreadable,
    WrongPin,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, .. } => write!(f, "cannot read '{}'", path.display()),
            Self::NoFile => f.write_str("the checkout holds no such file"),
            Self::NoOverload => f.write_str("no overload's parameters begin as cited"),
            Self::NoName => f.write_str("the file declares no such name"),
            Self::NoProject => f.write_str("the checkout holds no such project"),
            Self::NotInFunction => f.write_str("the function holds no such name"),
            Self::Unreadable => f.write_str("no name reads in the citation"),
            Self::WrongPin => f.write_str("the constant is not the project's pin"),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::NoFile
            | Self::NoOverload
            | Self::NoName
            | Self::NoProject
            | Self::NotInFunction
            | Self::Unreadable
            | Self::WrongPin => None,
        }
    }
}

impl From<Missing> for Error {
    fn from(missing: Missing) -> Self {
        match missing {
            Missing::Name => Self::NoName,
            Missing::Overload => Self::NoOverload,
            Missing::InFunction => Self::NotInFunction,
        }
    }
}

/// Finds each citation in the line comments of a source file, a comment of
/// several lines read as one text, whether it starts its line or follows
/// code.
pub(crate) fn find(source: &str) -> Vec<Citation> {
    let mut citations = Vec::new();
    let mut comment = Comment::default();
    for (index, line) in source.lines().enumerate() {
        let Some(start) = comment_start(line) else {
            comment.flush(&mut citations);
            continue;
        };
        // A comment after code starts a comment of its own.
        if !line[..start].trim().is_empty() {
            comment.flush(&mut citations);
        }
        let text = line[start + 2..].trim_start_matches(['/', '!']).trim();
        comment.push(index + 1, text);
    }
    comment.flush(&mut citations);
    citations
}

fn comment_start(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'/' if bytes.get(at + 1) == Some(&b'/') => return Some(at),
            b'"' => at = quoted_end(bytes, at, b'"'),
            b'\'' => at = character_end(bytes, at),
            _ => at += 1,
        }
    }
    None
}

/// Returns where a character literal opening at `at` ends; a quote that opens
/// none, such as a Rust lifetime's, ends right after itself.
fn character_end(bytes: &[u8], at: usize) -> usize {
    if bytes.get(at + 1) == Some(&b'\\') {
        return find_from(bytes, at + 2, b"'").map_or(at + 1, |end| end + 1);
    }
    if bytes.get(at + 2) == Some(&b'\'') {
        return at + 3;
    }
    at + 1
}

pub(crate) struct Upstream {
    checkout: PathBuf,
    files: HashMap<PathBuf, Declarations>,
}

impl Upstream {
    pub(crate) fn new(checkout: &Path) -> Self {
        Self {
            checkout: checkout.to_owned(),
            files: HashMap::new(),
        }
    }

    pub(crate) fn resolve(&mut self, citation: &Citation) -> Result<(), Error> {
        let root = match &citation.cited {
            Cited::File { project, .. } => {
                let (_, folder, _) = PROJECTS
                    .iter()
                    .find(|(name, _, _)| name == project)
                    .ok_or(Error::NoProject)?;
                self.checkout.join(folder)
            }
            Cited::Name(_) | Cited::Unreadable(_) if citation.path.starts_with(BOT_API_PREFIX) => {
                self.checkout.clone()
            }
            Cited::Name(_) | Cited::Unreadable(_) => self.checkout.join("td"),
        };
        // A path that leaves its project's folder names no pinned file.
        let relative = Path::new(&citation.path);
        let contained = relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
        let path = root.join(relative);
        if !contained || !path.is_file() {
            return Err(Error::NoFile);
        }

        match &citation.cited {
            Cited::File { project, constant } => {
                let pinned = PROJECTS
                    .iter()
                    .find(|(name, _, _)| name == project)
                    .is_some_and(|(_, _, pin)| {
                        ["crate::pins::", "support::pins::"]
                            .iter()
                            .any(|module| constant.strip_prefix(module) == Some(pin))
                    });
                if pinned { Ok(()) } else { Err(Error::WrongPin) }
            }
            Cited::Name(name) => Ok(self.declarations(&path)?.find(name)?),
            Cited::Unreadable(_) => Err(Error::Unreadable),
        }
    }

    fn declarations(&mut self, path: &Path) -> Result<&Declarations, Error> {
        if !self.files.contains_key(path) {
            let bytes = fs::read(path).map_err(|source| Error::Io {
                path: path.to_owned(),
                source,
            })?;
            let source = String::from_utf8_lossy(&bytes);
            let declarations = if path.extension().is_some_and(|extension| extension == "tl") {
                Declarations::of_tl(&source)
            } else {
                Declarations::of_cpp(&source)
            };
            self.files.insert(path.to_owned(), declarations);
        }
        self.files.get(path).ok_or(Error::NoName)
    }
}

#[derive(Default)]
struct Comment {
    text: String,
    /// Each line's first byte in `text`, with the line's number.
    starts: Vec<(usize, usize)>,
}

impl Comment {
    fn push(&mut self, line: usize, text: &str) {
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        self.starts.push((self.text.len(), line));
        self.text.push_str(text);
    }

    fn line_at(&self, offset: usize) -> usize {
        self.starts
            .iter()
            .take_while(|(start, _)| *start <= offset)
            .last()
            .map_or(0, |(_, line)| *line)
    }

    fn flush(&mut self, citations: &mut Vec<Citation>) {
        for (offset, path, cited) in cite(&self.text) {
            citations.push(Citation {
                line: self.line_at(offset),
                path,
                cited,
            });
        }
        self.text.clear();
        self.starts.clear();
    }
}

fn cite(text: &str) -> Vec<(usize, String, Cited)> {
    const PORTED: &str = "Ported from ";

    let mut found = Vec::new();
    for (begin, _) in text.match_indices(PORTED) {
        let rest = &text[begin + PORTED.len()..];
        let sentence = &rest[..sentence_end(rest)];
        if let Some((paths, project, constant)) = header(sentence) {
            for path in paths {
                let cited = Cited::File {
                    project: project.clone(),
                    constant: constant.clone(),
                };
                found.push((begin, path, cited));
            }
        } else if let Some((path, after)) = leading_path(sentence) {
            let whole = &text[begin..begin + PORTED.len() + sentence.len()];
            cite_names(&mut found, begin, path, after, whole);
        }
    }

    for (begin, _) in text.match_indices('(') {
        let rest = &text[begin + 1..];
        let Some((first_path, _)) = leading_path(rest).filter(|(_, after)| after.starts_with(','))
        else {
            continue;
        };
        let Some(end) = closing(rest) else {
            let whole = text[begin..].to_owned();
            found.push((begin, first_path, Cited::Unreadable(whole)));
            continue;
        };
        let whole = &text[begin..begin + end + 2];
        for group in split_top(&rest[..end], ';') {
            match leading_path(group.trim_start()) {
                Some((path, after)) => cite_names(&mut found, begin, path, after, whole),
                None => {
                    let unreadable = Cited::Unreadable(whole.to_owned());
                    found.push((begin, first_path.clone(), unreadable));
                }
            }
        }
    }
    found.sort_by_key(|(begin, _, _)| *begin);
    found
}

fn cite_names(
    found: &mut Vec<(usize, String, Cited)>,
    begin: usize,
    path: String,
    after: &str,
    whole: &str,
) {
    let listed = after.strip_prefix(',').map(names).unwrap_or_default();
    if listed.is_empty() {
        found.push((begin, path, Cited::Unreadable(whole.to_owned())));
        return;
    }
    for name in listed {
        found.push((begin, path.clone(), Cited::Name(name)));
    }
}

fn sentence_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut depth = 0_usize;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'.' if depth == 0 && bytes.get(index + 1).is_none_or(|next| *next == b' ') => {
                return index;
            }
            _ => {}
        }
    }
    text.len()
}

/// Reads a module header's `<files> of <project> at the commit in
/// <constant>`.
fn header(sentence: &str) -> Option<(Vec<String>, String, String)> {
    let (head, constant) = sentence.split_once(" at the commit in ")?;
    let (files, project) = head.rsplit_once(" of ")?;
    let mut paths = Vec::new();
    for part in files.split(" and ").flat_map(|part| part.split(", ")) {
        let part = part.trim_matches(|c| c == ',' || c == ' ');
        let (path, rest) = leading_path(part)?;
        if !rest.is_empty() {
            return None;
        }
        paths.push(path);
    }
    Some((paths, project.trim().to_owned(), constant.trim().to_owned()))
}

fn leading_path(text: &str) -> Option<(String, &str)> {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || "_./+-".contains(c)))
        .unwrap_or(text.len());
    let path = text[..end].trim_end_matches('.');
    let cited = path.contains('/') && EXTENSIONS.iter().any(|extension| path.ends_with(extension));
    cited.then(|| (path.to_owned(), &text[path.len()..]))
}

/// Returns where the parenthesis closes whose opening one comes right
/// before `text`.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 1_usize;
    for (index, byte) in text.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_usize;
    let mut start = 0;
    for (index, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if c == separator && depth == 0 => {
                parts.push(&text[start..index]);
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// Reads the names a citation lists after its path, up to the first part
/// that is no name, such as a qualifier.
fn names(text: &str) -> Vec<Name> {
    split_top(text, ',')
        .into_iter()
        .map_while(|part| name(part.trim()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cited(path: &str, name_text: &str) -> (String, Cited) {
        let name = name(name_text).unwrap_or_else(|| panic!("{name_text} reads as a name"));
        (path.to_owned(), Cited::Name(name))
    }

    fn found(source: &str) -> Vec<(String, Cited)> {
        find(source)
            .into_iter()
            .map(|citation| (citation.path, citation.cited))
            .collect()
    }

    fn kind(result: &Result<(), Error>) -> &'static str {
        match result {
            Ok(()) => "found",
            Err(Error::Io { .. }) => "Io",
            Err(Error::NoFile) => "NoFile",
            Err(Error::NoOverload) => "NoOverload",
            Err(Error::NoName) => "NoName",
            Err(Error::NoProject) => "NoProject",
            Err(Error::NotInFunction) => "NotInFunction",
            Err(Error::Unreadable) => "Unreadable",
            Err(Error::WrongPin) => "WrongPin",
        }
    }

    #[test]
    fn a_comment_cites_each_name_of_each_file_it_lists() {
        let header = |path: &str| {
            let cited = Cited::File {
                project: "TDLib".to_owned(),
                constant: "crate::pins::TDLIB_COMMIT".to_owned(),
            };
            (path.to_owned(), cited)
        };
        let cases = [
            (
                "one name",
                "// The cap (telegram-bot-api/Client.cpp, Client::get_formatted_text()).\n",
                vec![cited(
                    "telegram-bot-api/Client.cpp",
                    "Client::get_formatted_text()",
                )],
            ),
            (
                "a name on the next line",
                concat!(
                    "    // Trimmed (td/telegram/MessageEntity.cpp,\n",
                    "    // fix_formatted_text()).\n"
                ),
                vec![cited(
                    "td/telegram/MessageEntity.cpp",
                    "fix_formatted_text()",
                )],
            ),
            (
                "two names, then a second file",
                concat!(
                    "/// Read back (td/telegram/MessagesManager.cpp,\n",
                    "///     MessagesManager::need_skip_bot_commands(),\n",
                    "///     MessagesManager::get_message_max_media_timestamp();\n",
                    "/// td/telegram/MessageContent.cpp, get_message_content_object()).\n",
                ),
                vec![
                    cited(
                        "td/telegram/MessagesManager.cpp",
                        "MessagesManager::need_skip_bot_commands()",
                    ),
                    cited(
                        "td/telegram/MessagesManager.cpp",
                        "MessagesManager::get_message_max_media_timestamp()",
                    ),
                    cited(
                        "td/telegram/MessageContent.cpp",
                        "get_message_content_object()",
                    ),
                ],
            ),
            (
                "an overload's leading parameters",
                concat!(
                    "//! Empty (telegram-bot-api/Client.cpp,\n",
                    "//!     Client::get_input_message_text(td::string text, ...)).\n",
                ),
                vec![cited(
                    "telegram-bot-api/Client.cpp",
                    "Client::get_input_message_text(td::string text)",
                )],
            ),
            (
                "a ported item with a qualifier",
                concat!(
                    "// Ported from td/telegram/misc.cpp, clean_input_string(), without its\n",
                    "// length limit.\n",
                ),
                vec![cited("td/telegram/misc.cpp", "clean_input_string()")],
            ),
            (
                "a name inside a function",
                concat!(
                    "// Ported from td/telegram/MessageEntity.cpp,\n",
                    "// is_valid_language_code in parse_html().\n",
                ),
                vec![cited(
                    "td/telegram/MessageEntity.cpp",
                    "is_valid_language_code in parse_html()",
                )],
            ),
            (
                "a class",
                "// Escaped (tdutils/td/utils/JsonBuilder.h, JsonOneChar).\n",
                vec![cited("tdutils/td/utils/JsonBuilder.h", "JsonOneChar")],
            ),
            (
                "a module's header",
                concat!(
                    "// Ported from tdutils/td/utils/utf8.h and tdutils/td/utils/utf8.cpp of\n",
                    "// TDLib at the commit in crate::pins::TDLIB_COMMIT.\n",
                ),
                vec![
                    header("tdutils/td/utils/utf8.h"),
                    header("tdutils/td/utils/utf8.cpp"),
                ],
            ),
            (
                "a comment after code",
                "x(); // The cap (telegram-bot-api/Client.cpp, Client::on_cmd()).\n",
                vec![cited("telegram-bot-api/Client.cpp", "Client::on_cmd()")],
            ),
            (
                "a comment after a lifetime",
                "fn f<'a>(s: &'a str) {} // (td/telegram/Td.cpp, Td::send_error()).\n",
                vec![cited("td/telegram/Td.cpp", "Td::send_error()")],
            ),
            (
                "prose with parentheses",
                "// The text (as sent, with spaces) stays.\n",
                Vec::new(),
            ),
            (
                "a path with no name",
                "// Built from (td/telegram/Td.cpp) alone.\n",
                Vec::new(),
            ),
            (
                "a string that holds a comment",
                "let s = \"// (td/telegram/Td.cpp, Td::send_error())\";\n",
                Vec::new(),
            ),
        ];
        for (name, source, expected) in cases {
            assert_eq!(found(source), expected, "{name}");
        }
    }

    #[test]
    fn a_citation_with_no_readable_name_is_found_unreadable() {
        let cases = [
            ("a path alone", "// Ported from td/telegram/misc.cpp.\n"),
            (
                "prose for a name",
                "// Ported from td/telegram/MessageEntity.cpp, the start of parse_html().\n",
            ),
            (
                "an open parenthesis",
                "// Sent (td/telegram/Td.cpp, Td::send_error()\n",
            ),
            (
                "a part with no path",
                "// Sent (td/telegram/Td.cpp, Td::send_error(); and so on).\n",
            ),
        ];
        for (case, source) in cases {
            let unreadable = find(source)
                .iter()
                .filter(|citation| matches!(citation.cited, Cited::Unreadable(_)))
                .count();
            assert_eq!(unreadable, 1, "{case}");
        }
    }

    #[test]
    fn a_citation_starts_on_the_line_its_comment_names_it() {
        let source = concat!(
            "fn a() {}\n",
            "// First (td/telegram/Td.cpp, Td::send_error()), then\n",
            "// second (td/telegram/Td.cpp,\n",
            "//     Td::init_options_and_network()).\n",
            "x(); // A third (td/telegram/Td.cpp,\n",
            "//     Td::send_error()).\n",
        );

        let lines: Vec<usize> = find(source).iter().map(|citation| citation.line).collect();

        assert_eq!(lines, [2, 3, 5]);
    }

    #[test]
    fn a_citation_resolves_under_its_project_folder() {
        let checkout = tempfile::tempdir().expect("a temporary folder");
        let bot_api = checkout.path().join("telegram-bot-api");
        let tdlib = checkout.path().join("td/td/telegram");
        fs::create_dir_all(&bot_api).expect("the server's folder");
        fs::create_dir_all(&tdlib).expect("TDLib's folder");
        fs::write(bot_api.join("Client.cpp"), "void Client::on_cmd() {\n}\n")
            .expect("a server file");
        fs::write(tdlib.join("Td.cpp"), "void Td::send_error() {\n}\n").expect("a TDLib file");
        let mut upstream = Upstream::new(checkout.path());
        let header = |project: &str, constant: &str| Citation {
            line: 1,
            path: "td/telegram/Td.cpp".to_owned(),
            cited: Cited::File {
                project: project.to_owned(),
                constant: constant.to_owned(),
            },
        };
        let comment = |source: &str| {
            let citations = find(source);
            assert_eq!(citations.len(), 1, "{source}");
            citations[0].clone()
        };
        let cases = [
            (
                "a server file",
                comment("// (telegram-bot-api/Client.cpp, Client::on_cmd())."),
                "found",
            ),
            (
                "a TDLib file",
                comment("// (td/telegram/Td.cpp, Td::send_error())."),
                "found",
            ),
            (
                "a name the file lacks",
                comment("// (td/telegram/Td.cpp, Td::missing())."),
                "NoName",
            ),
            (
                "parameters no overload begins with",
                comment("// (td/telegram/Td.cpp, Td::send_error(int code))."),
                "NoOverload",
            ),
            (
                "a name the function lacks",
                comment("// (td/telegram/Td.cpp, code in Td::send_error())."),
                "NotInFunction",
            ),
            (
                "a file the checkout lacks",
                comment("// (td/telegram/Missing.cpp, Td::send_error())."),
                "NoFile",
            ),
            (
                "a path that leaves its project",
                comment("// (td/../td/telegram/Td.cpp, Td::send_error())."),
                "NoFile",
            ),
            (
                "an absolute path",
                comment("// (/usr/include/stdio.h, printf())."),
                "NoFile",
            ),
            (
                "an unreadable name",
                comment("// Sent (td/telegram/Td.cpp, Td::send_error()"),
                "Unreadable",
            ),
            (
                "a header",
                header("TDLib", "crate::pins::TDLIB_COMMIT"),
                "found",
            ),
            (
                "a test's header",
                header("TDLib", "support::pins::TDLIB_COMMIT"),
                "found",
            ),
            (
                "a header with another pin",
                header("TDLib", "crate::pins::BOT_API_COMMIT"),
                "WrongPin",
            ),
            (
                "a header with another module",
                header("TDLib", "bogus::TDLIB_COMMIT"),
                "WrongPin",
            ),
            (
                "a header with no module",
                header("TDLib", "TDLIB_COMMIT"),
                "WrongPin",
            ),
            (
                "a header of an unknown project",
                header("cmark", "crate::pins::TDLIB_COMMIT"),
                "NoProject",
            ),
        ];
        for (case, citation, expected) in cases {
            assert_eq!(kind(&upstream.resolve(&citation)), expected, "{case}");
        }
    }

    #[test]
    fn a_citation_displays_its_path_and_name() {
        let citations = find(concat!(
            "// (telegram-bot-api/Client.cpp,\n",
            "//     Client::get_input_message_text(td::string text, ...)).\n",
            "// Ported from td/telegram/MessageEntity.cpp,\n",
            "// is_valid_language_code in parse_html().\n",
        ));

        let texts: Vec<String> = citations.iter().map(ToString::to_string).collect();

        assert_eq!(
            texts,
            [
                "telegram-bot-api/Client.cpp, Client::get_input_message_text(td::string text)",
                "td/telegram/MessageEntity.cpp, is_valid_language_code in parse_html()",
            ]
        );
    }
}
