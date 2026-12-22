use std::fmt;
use std::ops::Range;

const KEYWORDS: [&str; 34] = [
    "alignas",
    "alignof",
    "auto",
    "bool",
    "case",
    "catch",
    "char",
    "const_cast",
    "decltype",
    "defined",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "float",
    "for",
    "if",
    "int",
    "long",
    "new",
    "noexcept",
    "reinterpret_cast",
    "return",
    "short",
    "signed",
    "sizeof",
    "static_assert",
    "static_cast",
    "switch",
    "throw",
    "typename",
    "unsigned",
    "void",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Name {
    /// Its components, outermost first: `Client::JsonMessage::store` has
    /// three.
    components: Vec<String>,
    /// The tokens of the leading parameters it gives: none for `()`, and
    /// `None` for a name written without parentheses.
    parameters: Option<Vec<String>>,
    /// The function it sits in, for `<name> in <function>()`.
    within: Option<Box<Name>>,
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.components.join("::"))?;
        if let Some(parameters) = &self.parameters {
            write!(f, "({})", written(parameters))?;
        }
        if let Some(within) = &self.within {
            write!(f, " in {within}")?;
        }
        Ok(())
    }
}

fn written(tokens: &[String]) -> String {
    tokens.join(" ").replace(" :: ", "::").replace(" ,", ",")
}

pub(crate) fn name(text: &str) -> Option<Name> {
    let tokens = lex(text).tokens;
    let mut parser = NameParser {
        tokens: &tokens,
        at: 0,
    };
    let name = parser.name()?;
    (parser.at == tokens.len()).then_some(name)
}

struct NameParser<'a> {
    tokens: &'a [String],
    at: usize,
}

impl<'a> NameParser<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.tokens.get(self.at).map(String::as_str)
    }

    fn name(&mut self) -> Option<Name> {
        let mut components = Vec::new();
        loop {
            components.push(self.component()?);
            if self.peek() == Some("<") {
                self.at = angle_end(self.tokens, self.at)? + 1;
            }
            if self.peek() != Some("::") {
                break;
            }
            self.at += 1;
        }
        let parameters = if self.peek() == Some("(") {
            let end = matching(self.tokens, self.at)?;
            let mut parameters = self.tokens[self.at + 1..end].to_vec();
            if let Some(ellipsis) = parameters.iter().position(|token| token == "...") {
                parameters.truncate(ellipsis);
                if parameters.last().is_some_and(|token| token == ",") {
                    parameters.pop();
                }
            }
            self.at = end + 1;
            Some(parameters)
        } else {
            None
        };
        let within = if self.peek() == Some("in") {
            self.at += 1;
            Some(Box::new(self.name()?))
        } else {
            None
        };
        Some(Name {
            components,
            parameters,
            within,
        })
    }

    fn component(&mut self) -> Option<String> {
        let token = self.peek()?;
        if token == "~" {
            self.at += 1;
            let identifier = self.peek().filter(|token| is_identifier(token))?.to_owned();
            self.at += 1;
            return Some(format!("~{identifier}"));
        }
        if token == "operator" {
            self.at += 1;
            if self.peek() == Some("(") && self.tokens.get(self.at + 1).is_some_and(|t| t == ")") {
                self.at += 2;
                return Some("operator()".to_owned());
            }
            let mut symbol = String::new();
            while let Some(token) = self.peek().filter(|token| *token != "(") {
                if is_identifier(token) {
                    symbol.push(' ');
                }
                symbol.push_str(token);
                self.at += 1;
            }
            return (!symbol.is_empty()).then(|| format!("operator{symbol}"));
        }
        if is_identifier(token) {
            self.at += 1;
            return Some(token.to_owned());
        }
        None
    }
}

#[derive(Debug)]
pub(crate) enum Missing {
    Name,
    Overload,
    InFunction,
}

pub(crate) struct Declarations {
    tokens: Vec<String>,
    entries: Vec<Declaration>,
}

struct Declaration {
    path: Vec<String>,
    /// The tokens of a function's parameters, and none for a macro or a TL name;
    /// `None` for anything else.
    parameters: Option<Vec<String>>,
    /// Where a function's body lies among the file's tokens; `None` for a
    /// declaration without one.
    body: Option<Range<usize>>,
}

impl Declarations {
    pub(crate) fn of_cpp(source: &str) -> Self {
        let Lexed { tokens, macros } = lex(source);
        let mut entries = Scanner {
            tokens: &tokens,
            at: 0,
            scopes: Vec::new(),
            entries: Vec::new(),
        }
        .scan();
        entries.extend(macros.into_iter().map(|name| Declaration {
            path: vec![name],
            parameters: Some(Vec::new()),
            body: None,
        }));
        Self { tokens, entries }
    }

    pub(crate) fn of_tl(source: &str) -> Self {
        let mut entries = Vec::new();
        for line in source.lines().map(str::trim) {
            if line.starts_with("//") {
                continue;
            }
            let Some((head, kind)) = line
                .strip_suffix(';')
                .and_then(|line| line.rsplit_once(" = "))
            else {
                continue;
            };
            let constructor = head.split([' ', '#']).next().unwrap_or_default();
            for name in [constructor, kind.trim()] {
                if !name.is_empty() {
                    entries.push(Declaration {
                        path: vec![name.to_owned()],
                        parameters: Some(Vec::new()),
                        body: None,
                    });
                }
            }
        }
        Self {
            tokens: Vec::new(),
            entries,
        }
    }

    pub(crate) fn find(&self, name: &Name) -> Result<(), Missing> {
        if let Some(function) = &name.within {
            let mut bodies = self
                .matching(function)
                .filter_map(|declaration| declaration.body.clone())
                .peekable();
            if bodies.peek().is_none() {
                return Err(Missing::Name);
            }
            let wanted = name.components.last().ok_or(Missing::Name)?;
            let used = bodies.any(|body| {
                self.tokens
                    .get(body)
                    .is_some_and(|tokens| tokens.contains(wanted))
            });
            return if used {
                Ok(())
            } else {
                Err(Missing::InFunction)
            };
        }

        let mut candidates = self.matching(name).peekable();
        let Some(leading) = &name.parameters else {
            return if candidates.peek().is_some() {
                Ok(())
            } else {
                Err(Missing::Name)
            };
        };
        let mut functions = candidates
            .filter_map(|declaration| declaration.parameters.as_ref())
            .peekable();
        if functions.peek().is_none() {
            return Err(Missing::Name);
        }
        if functions.any(|parameters| parameters.starts_with(leading)) {
            Ok(())
        } else {
            Err(Missing::Overload)
        }
    }

    fn matching<'a>(&'a self, name: &'a Name) -> impl Iterator<Item = &'a Declaration> + 'a {
        self.entries
            .iter()
            .filter(move |declaration| declaration.path.ends_with(&name.components))
    }
}

struct Lexed {
    tokens: Vec<String>,
    macros: Vec<String>,
}

/// Splits C++ source into tokens, leaving out comments, string and character
/// literals, and preprocessor directives, whose `#define`s it lists.
fn lex(source: &str) -> Lexed {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut macros = Vec::new();
    let mut at = 0;
    let mut line_start = true;
    while let Some(&byte) = bytes.get(at) {
        if byte == b'\n' {
            line_start = true;
            at += 1;
            continue;
        }
        if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        if line_start && byte == b'#' {
            let end = directive_end(bytes, at);
            macros.extend(defined_macro(&bytes[at..end]));
            at = end;
            continue;
        }
        line_start = false;
        let next = bytes.get(at + 1).copied();
        if byte == b'/' && next == Some(b'/') {
            at = find_from(bytes, at, b"\n").unwrap_or(bytes.len());
        } else if byte == b'/' && next == Some(b'*') {
            at = find_from(bytes, at + 2, b"*/").map_or(bytes.len(), |end| end + 2);
        } else if byte == b'"' {
            at = quoted_end(bytes, at, b'"');
        } else if byte == b'\'' {
            at = quoted_end(bytes, at, b'\'');
        } else if is_identifier_start(byte) {
            let start = at;
            while bytes.get(at).is_some_and(|byte| is_identifier_byte(*byte)) {
                at += 1;
            }
            let word = String::from_utf8_lossy(&bytes[start..at]).into_owned();
            match (word.as_str(), bytes.get(at)) {
                ("R" | "LR" | "uR" | "UR" | "u8R", Some(b'"')) => at = raw_end(bytes, at),
                ("L" | "u" | "U" | "u8", Some(b'"')) => at = quoted_end(bytes, at, b'"'),
                ("L" | "u" | "U" | "u8", Some(b'\'')) => at = quoted_end(bytes, at, b'\''),
                _ => tokens.push(word),
            }
        } else if byte.is_ascii_digit() {
            while bytes
                .get(at)
                .is_some_and(|byte| is_identifier_byte(*byte) || *byte == b'.' || *byte == b'\'')
            {
                at += 1;
            }
            tokens.push("0".to_owned());
        } else {
            let length = punctuation_length(&bytes[at..]);
            tokens.push(String::from_utf8_lossy(&bytes[at..at + length]).into_owned());
            at += length;
        }
    }
    Lexed { tokens, macros }
}

fn punctuation_length(bytes: &[u8]) -> usize {
    const LONG: [&[u8]; 9] = [
        b"...", b"::", b"->", b"==", b"!=", b"<=", b">=", b"&&", b"||",
    ];
    if let Some(symbol) = LONG.iter().find(|symbol| bytes.starts_with(symbol)) {
        return symbol.len();
    }
    // A character past ASCII stays one token.
    match bytes.first() {
        Some(byte) if *byte >= 0xc0 => {
            1 + bytes
                .iter()
                .skip(1)
                .take_while(|byte| (**byte & 0xc0) == 0x80)
                .count()
        }
        _ => 1,
    }
}

fn is_identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_identifier(token: &str) -> bool {
    token.bytes().next().is_some_and(is_identifier_start) && token.bytes().all(is_identifier_byte)
}

pub(crate) fn find_from(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|position| from + position)
}

fn directive_end(bytes: &[u8], at: usize) -> usize {
    let mut end = at;
    while let Some(newline) = find_from(bytes, end, b"\n") {
        let line = &bytes[end..newline];
        if !line.trim_ascii_end().ends_with(b"\\") {
            return newline;
        }
        end = newline + 1;
    }
    bytes.len()
}

fn defined_macro(directive: &[u8]) -> Option<String> {
    let rest = directive.strip_prefix(b"#")?.trim_ascii_start();
    let rest = rest.strip_prefix(b"define")?.trim_ascii_start();
    let end = rest
        .iter()
        .position(|byte| !is_identifier_byte(*byte))
        .unwrap_or(rest.len());
    (end > 0).then(|| String::from_utf8_lossy(&rest[..end]).into_owned())
}

/// Returns where a quoted literal opening at `at` ends; a quote left open
/// ends at its line's end.
pub(crate) fn quoted_end(bytes: &[u8], at: usize, quote: u8) -> usize {
    let mut end = at + 1;
    while let Some(&byte) = bytes.get(end) {
        match byte {
            b'\\' => end += 2,
            b'\n' => return end,
            byte if byte == quote => return end + 1,
            _ => end += 1,
        }
    }
    bytes.len()
}

fn raw_end(bytes: &[u8], at: usize) -> usize {
    let Some(open) = find_from(bytes, at, b"(") else {
        return bytes.len();
    };
    let mut terminator = vec![b')'];
    terminator.extend_from_slice(&bytes[at + 1..open]);
    terminator.push(b'"');
    find_from(bytes, open, &terminator).map_or(bytes.len(), |end| end + terminator.len())
}

fn matching(tokens: &[String], open: usize) -> Option<usize> {
    let (opening, closing) = match tokens.get(open)?.as_str() {
        "(" => ("(", ")"),
        "[" => ("[", "]"),
        "{" => ("{", "}"),
        _ => return None,
    };
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token == opening {
            depth += 1;
        } else if token == closing {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

fn angle_end(tokens: &[String], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut index = open;
    while let Some(token) = tokens.get(index) {
        match token.as_str() {
            "<" => depth += 1,
            ">" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            "(" | "[" => {
                index = matching(tokens, index)?;
            }
            ";" | "{" | "}" => return None,
            _ => {}
        }
        index += 1;
    }
    None
}

fn angle_start(tokens: &[String], close: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for index in (0..=close).rev() {
        match tokens[index].as_str() {
            ">" => depth += 1,
            "<" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            ";" | "{" | "}" => return None,
            _ => {}
        }
    }
    None
}

/// A reader of the declarations in C++ tokens, which qualifies each by the
/// classes it sits in and leaves namespaces out, as citations write them.
struct Scanner<'a> {
    tokens: &'a [String],
    at: usize,
    /// Each open scope: a class with its qualified name, or `None` for a
    /// namespace.
    scopes: Vec<Option<Vec<String>>>,
    entries: Vec<Declaration>,
}

impl<'a> Scanner<'a> {
    fn scan(mut self) -> Vec<Declaration> {
        while self.at < self.tokens.len() {
            self.item();
        }
        self.entries
    }

    fn token(&self, index: usize) -> Option<&'a str> {
        self.tokens.get(index).map(String::as_str)
    }

    fn peek(&self, ahead: usize) -> Option<&'a str> {
        self.token(self.at + ahead)
    }

    fn class_path(&self) -> Vec<String> {
        self.scopes
            .iter()
            .rev()
            .find_map(Clone::clone)
            .unwrap_or_default()
    }

    fn declare(
        &mut self,
        name: Vec<String>,
        parameters: Option<Vec<String>>,
        body: Option<Range<usize>>,
    ) {
        let mut path = self.class_path();
        path.extend(name);
        self.entries.push(Declaration {
            path,
            parameters,
            body,
        });
    }

    fn item(&mut self) {
        let Some(token) = self.peek(0) else {
            return;
        };
        match token {
            "}" => {
                self.scopes.pop();
                self.at += 1;
            }
            ";" | ":" => self.at += 1,
            "namespace" => self.namespace(),
            "extern" if self.peek(1) == Some("{") => {
                self.scopes.push(None);
                self.at += 2;
            }
            "template" => {
                self.at += 1;
                if self.peek(0) == Some("<") {
                    self.at = angle_end(self.tokens, self.at).map_or(self.at + 1, |end| end + 1);
                }
            }
            "public" | "private" | "protected" if self.peek(1) == Some(":") => self.at += 2,
            "class" | "struct" | "union" => self.class(),
            "enum" => self.enumeration(),
            "using" => self.using(),
            "typedef" => self.typedef(),
            "static_assert" => self.skip_statement(),
            "{" => {
                self.at = matching(self.tokens, self.at).map_or(self.tokens.len(), |end| end + 1)
            }
            _ => self.declaration(),
        }
    }

    fn namespace(&mut self) {
        self.at += 1;
        while let Some(token) = self.peek(0) {
            match token {
                "{" => {
                    self.scopes.push(None);
                    self.at += 1;
                    return;
                }
                "=" | ";" => {
                    self.skip_statement();
                    return;
                }
                _ => self.at += 1,
            }
        }
    }

    fn skip_attributes(&mut self) {
        loop {
            match self.peek(0) {
                Some("[") if self.peek(1) == Some("[") => {
                    self.at =
                        matching(self.tokens, self.at).map_or(self.tokens.len(), |end| end + 1);
                }
                Some("alignas" | "__attribute__" | "__declspec") if self.peek(1) == Some("(") => {
                    self.at =
                        matching(self.tokens, self.at + 1).map_or(self.tokens.len(), |end| end + 1);
                }
                _ => return,
            }
        }
    }

    fn class(&mut self) {
        let start = self.at;
        self.at += 1;
        self.skip_attributes();
        let mut name = Vec::new();
        while let Some(token) = self
            .peek(0)
            .filter(|token| is_identifier(token) && *token != "final")
        {
            // An identifier right before another is a macro, such as an
            // export attribute.
            if name.is_empty()
                && self
                    .peek(1)
                    .is_some_and(|next| is_identifier(next) && next != "final")
            {
                self.at += 1;
                continue;
            }
            name.push(token.to_owned());
            self.at += 1;
            if self.peek(0) == Some("<") {
                self.at = angle_end(self.tokens, self.at).map_or(self.at + 1, |end| end + 1);
            }
            if self.peek(0) != Some("::") {
                break;
            }
            self.at += 1;
        }
        if self.peek(0) == Some("final") {
            self.at += 1;
        }
        match self.peek(0) {
            Some("{" | ":") => {
                while self
                    .peek(0)
                    .is_some_and(|token| token != "{" && token != ";")
                {
                    self.at += 1;
                }
                if self.peek(0) != Some("{") {
                    return;
                }
                let mut path = self.class_path();
                if !name.is_empty() {
                    path.extend(name);
                    self.entries.push(Declaration {
                        path: path.clone(),
                        parameters: None,
                        body: None,
                    });
                }
                self.scopes.push(Some(path));
                self.at += 1;
            }
            // A forward declaration declares nothing a citation names.
            Some(";") if !name.is_empty() => self.at += 1,
            _ => {
                self.at = start;
                self.declaration();
            }
        }
    }

    fn enumeration(&mut self) {
        let start = self.at;
        self.at += 1;
        let scoped = matches!(self.peek(0), Some("class" | "struct"));
        if scoped {
            self.at += 1;
        }
        self.skip_attributes();
        let name = self
            .peek(0)
            .filter(|token| is_identifier(token))
            .map(str::to_owned);
        if name.is_some() {
            self.at += 1;
        }
        if self.peek(0) == Some(":") {
            while self
                .peek(0)
                .is_some_and(|token| token != "{" && token != ";")
            {
                self.at += 1;
            }
        }
        match self.peek(0) {
            Some("{") => {}
            Some(";") if name.is_some() => {
                self.at += 1;
                return;
            }
            _ => {
                self.at = start;
                self.declaration();
                return;
            }
        }
        let mut path = self.class_path();
        if let Some(name) = name {
            path.push(name);
            self.entries.push(Declaration {
                path: path.clone(),
                parameters: None,
                body: None,
            });
        }
        let tokens = self.tokens;
        let end = matching(tokens, self.at).unwrap_or(tokens.len());
        let mut expect_name = true;
        let mut index = self.at + 1;
        while index < end {
            match tokens[index].as_str() {
                "," => expect_name = true,
                "(" | "[" | "{" => {
                    index = matching(tokens, index).unwrap_or(end);
                    expect_name = false;
                }
                token if expect_name && is_identifier(token) => {
                    let mut enumerator = path.clone();
                    enumerator.push(token.to_owned());
                    self.entries.push(Declaration {
                        path: enumerator,
                        parameters: None,
                        body: None,
                    });
                    if !scoped {
                        self.declare(vec![token.to_owned()], None, None);
                    }
                    expect_name = false;
                }
                _ => expect_name = false,
            }
            index += 1;
        }
        self.at = end + 1;
    }

    fn using(&mut self) {
        self.at += 1;
        if let (Some(name), Some("=")) = (
            self.peek(0).filter(|token| is_identifier(token)),
            self.peek(1),
        ) {
            let name = name.to_owned();
            self.declare(vec![name], None, None);
        }
        self.skip_statement();
    }

    fn typedef(&mut self) {
        let start = self.at;
        self.skip_statement();
        let end = self.at.saturating_sub(1);
        // A pointer to a function names itself as `(*name)`; any other
        // typedef names itself last.
        let pointer = (start..end).find(|index| {
            self.token(*index) == Some("*")
                && self.token(index + 1).is_some_and(is_identifier)
                && self.token(index + 2) == Some(")")
        });
        let name = match pointer {
            Some(index) => self.token(index + 1),
            None => self
                .token(end.saturating_sub(1))
                .filter(|token| is_identifier(token)),
        };
        if let Some(name) = name.map(str::to_owned) {
            self.declare(vec![name], None, None);
        }
    }

    /// Moves past the statement's `;`, or to the `}` that closes its scope.
    fn skip_statement(&mut self) {
        while let Some(token) = self.peek(0) {
            match token {
                ";" => {
                    self.at += 1;
                    return;
                }
                "}" => return,
                "(" | "[" | "{" => {
                    self.at =
                        matching(self.tokens, self.at).map_or(self.tokens.len(), |end| end + 1);
                }
                _ => self.at += 1,
            }
        }
    }

    fn declaration(&mut self) {
        let start = self.at;
        let mut index = self.at;
        while let Some(token) = self.token(index) {
            match token {
                ";" => {
                    self.declare_variable(start, index);
                    self.at = index + 1;
                    return;
                }
                "}" => {
                    self.at = index;
                    return;
                }
                "=" => {
                    self.declare_variable(start, index);
                    self.at = index;
                    self.skip_statement();
                    return;
                }
                "{" => {
                    self.declare_variable(start, index);
                    self.at = matching(self.tokens, index).map_or(self.tokens.len(), |end| end + 1);
                    if self.peek(0) == Some(";") {
                        self.at += 1;
                    }
                    return;
                }
                "operator" => {
                    // An operator's symbol, such as `=` or `()`, belongs to its
                    // name rather than to the declaration.
                    index += 1;
                    if self.token(index) == Some("(") && self.token(index + 1) == Some(")") {
                        index += 1;
                    } else {
                        while self.token(index + 1).is_some_and(|token| token != "(") {
                            index += 1;
                        }
                    }
                }
                "(" => {
                    if let Some(name) = name_before(&self.tokens[start..index]) {
                        self.at = index;
                        self.function(name);
                        return;
                    }
                    index = matching(self.tokens, index).unwrap_or(self.tokens.len());
                }
                "[" => index = matching(self.tokens, index).unwrap_or(self.tokens.len()),
                _ => {}
            }
            index += 1;
        }
        self.at = index;
    }

    fn declare_variable(&mut self, start: usize, end: usize) {
        let mut end = end;
        while end > start && self.token(end - 1) == Some("]") {
            match (start..end - 1)
                .rev()
                .find(|index| self.token(*index) == Some("["))
            {
                Some(open) => end = open,
                None => return,
            }
        }
        if end < start + 2 {
            return;
        }
        if let Some(name) = self
            .token(end - 1)
            .filter(|token| is_identifier(token) && !KEYWORDS.contains(token))
        {
            let name = name.to_owned();
            self.declare(vec![name], None, None);
        }
    }

    fn function(&mut self, name: Vec<String>) {
        let open = self.at;
        let Some(close) = matching(self.tokens, open) else {
            self.at = self.tokens.len();
            return;
        };
        let parameters = self.tokens[open + 1..close].to_vec();
        let mut index = close + 1;
        loop {
            match self.token(index) {
                Some(
                    "const" | "volatile" | "override" | "final" | "mutable" | "&" | "&&" | "try",
                ) => index += 1,
                Some("noexcept" | "throw" | "__attribute__") => {
                    index += 1;
                    if self.token(index) == Some("(") {
                        index =
                            matching(self.tokens, index).map_or(self.tokens.len(), |end| end + 1);
                    }
                }
                Some("[") => {
                    index = matching(self.tokens, index).map_or(self.tokens.len(), |end| end + 1)
                }
                Some("->") => index = self.trailing_return_end(index + 1),
                Some(":") => index = self.initializers_end(index + 1),
                Some("{") => {
                    let end = matching(self.tokens, index).unwrap_or(self.tokens.len());
                    self.declare(name, Some(parameters), Some(index + 1..end));
                    self.at = end + 1;
                    while self.peek(0) == Some("catch") {
                        self.at += 1;
                        for bracket in ["(", "{"] {
                            if self.peek(0) == Some(bracket) {
                                self.at = matching(self.tokens, self.at)
                                    .map_or(self.tokens.len(), |end| end + 1);
                            }
                        }
                    }
                    return;
                }
                Some(token)
                    if is_macro(token)
                        && matches!(self.token(index + 1), Some(";" | "{" | "=")) =>
                {
                    index += 1;
                }
                Some(token) if is_identifier(token) => {
                    // The parentheses held a macro's arguments: a new
                    // declaration starts here.
                    self.at = index;
                    return;
                }
                _ => {
                    self.declare(name, Some(parameters), None);
                    self.at = index;
                    return;
                }
            }
        }
    }

    fn trailing_return_end(&self, from: usize) -> usize {
        let mut index = from;
        while let Some(token) = self.token(index) {
            match token {
                "{" | ";" | "=" => return index,
                "(" | "[" => {
                    index = matching(self.tokens, index).map_or(self.tokens.len(), |end| end + 1)
                }
                "<" => index = angle_end(self.tokens, index).map_or(index + 1, |end| end + 1),
                _ => index += 1,
            }
        }
        index
    }

    fn initializers_end(&self, from: usize) -> usize {
        let mut index = from;
        loop {
            while let Some(token) = self.token(index) {
                match token {
                    "(" | "{" => break,
                    "<" => index = angle_end(self.tokens, index).map_or(index + 1, |end| end + 1),
                    ";" => return index,
                    _ => index += 1,
                }
            }
            if self.token(index).is_none() {
                return index;
            }
            index = matching(self.tokens, index).map_or(self.tokens.len(), |end| end + 1);
            if self.token(index) == Some("...") {
                index += 1;
            }
            if self.token(index) != Some(",") {
                return index;
            }
            index += 1;
        }
    }
}

/// Reads the qualified name that ends `tokens`, which a function's
/// parameters follow; `None` where they follow a keyword or nothing.
fn name_before(tokens: &[String]) -> Option<Vec<String>> {
    let mut components = Vec::new();
    let mut end = tokens.len();
    loop {
        let (component, start) = component_before(tokens, end)?;
        components.push(component);
        end = start;
        if end == 0 || tokens[end - 1] != "::" {
            break;
        }
        end -= 1;
    }
    components.reverse();
    let last = components.last()?;
    (!KEYWORDS.contains(&last.as_str())).then_some(components)
}

fn component_before(tokens: &[String], end: usize) -> Option<(String, usize)> {
    let last = tokens.get(end.checked_sub(1)?)?;
    // An operator's symbol spans up to three tokens, as in `operator<<=`, and
    // an identifier in it takes a space, as in `operator bool`.
    for back in 2..=4 {
        let Some(start) = end.checked_sub(back) else {
            continue;
        };
        if tokens[start] == "operator" {
            let symbol: String = tokens[start + 1..end]
                .iter()
                .map(|token| {
                    if is_identifier(token) {
                        format!(" {token}")
                    } else {
                        token.clone()
                    }
                })
                .collect();
            return Some((format!("operator{symbol}"), start));
        }
    }
    if last == ">" {
        let open = angle_start(tokens, end - 1)?;
        let identifier = tokens.get(open.checked_sub(1)?)?;
        return is_identifier(identifier).then(|| (identifier.clone(), open - 1));
    }
    if !is_identifier(last) {
        return None;
    }
    if end >= 2 && tokens[end - 2] == "~" {
        return Some((format!("~{last}"), end - 2));
    }
    Some((last.clone(), end - 1))
}

fn is_macro(token: &str) -> bool {
    token.bytes().any(|byte| byte.is_ascii_uppercase())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(result: &Result<(), Missing>) -> &'static str {
        match result {
            Ok(()) => "found",
            Err(Missing::Name) => "NoName",
            Err(Missing::Overload) => "NoOverload",
            Err(Missing::InFunction) => "NotInFunction",
        }
    }

    fn resolves(source: &str, name_text: &str) -> Result<(), Missing> {
        let name = name(name_text).unwrap_or_else(|| panic!("{name_text} reads as a name"));
        Declarations::of_cpp(source).find(&name)
    }

    const CPP: &str = r#"
#define MAX_LENGTH 4096
#define CHECK(condition) do { } while (false)

namespace td {

class JsonOneChar {
 public:
  explicit JsonOneChar(unsigned int c) : c_(c) {
  }
  unsigned int c_;
};

TD_WARN_UNUSED_RESULT Status fix_formatted_text(string &text, bool allow_empty);

Status fix_formatted_text(string &text, bool allow_empty) {
  auto is_valid_language_code = [](Slice code) { return !code.empty(); };
  unused_call("not_declared()");
  return Status::OK();
}

class SendMessageQuery final : public Td::ResultHandler {
  Promise<Unit> promise_;

 public:
  explicit SendMessageQuery(Promise<Unit> &&promise)
      : promise_(std::move(promise)), count_{0} {
  }

  void send(int32 flags, DialogId dialog_id) {
    if (flags > 0) {
      call_only_here(flags);
    }
  }

  class Nested {
    int depth() const;
  };
};

class ListNode {
 public:
  ListNode &operator=(ListNode &&other) noexcept {
    return *this;
  }
  ListNode &operator+=(const ListNode &other);
  ListNode &operator<<=(int shift);
  void connect(ListNode *to) {
  }
};

class Client::JsonMessage final : public td::Jsonable {
 public:
  void store(td::JsonValueScope *scope) const;
};

void Client::JsonMessage::store(td::JsonValueScope *scope) const {
  auto object = scope->enter_object();
}

Query::Query(td::vector<td::BufferSlice> &&container, td::Slice token) : token_(token) {
}

Query::~Query() = default;

td::Result<int> Client::get_input_message_text(const Query *query) {
  return 0;
}

td::Result<int> Client::get_input_message_text(td::string text, td::string parse_mode) {
  return 1;
}

StringBuilder &StringBuilder::operator<<(int x) {
  return *this;
}

template <>
inline uint32 Hash<char>::operator()(const char &value) const {
  return 0;
}

template <class T>
T trim(T str) {
  return str;
}

REGISTER_SOMETHING(arguments)

int after_a_macro(int x) {
  return x;
}

enum class Type : int32 { Bold, Italic = 2, Size };

static const char *const SPACES[] = {"\x20", "\xc2\xa0"};

using Callback = std::function<void(int)>;

}  // namespace td
"#;

    #[test]
    fn a_name_resolves_where_the_source_declares_it() {
        let cases = [
            ("a macro", "MAX_LENGTH"),
            ("a function-like macro", "CHECK()"),
            ("a class", "JsonOneChar"),
            ("an in-class constructor", "JsonOneChar::JsonOneChar()"),
            ("a free function", "fix_formatted_text()"),
            ("an in-class member", "SendMessageQuery::send()"),
            (
                "a member's leading parameters",
                "SendMessageQuery::send(int32 flags)",
            ),
            (
                "a nested class's member",
                "SendMessageQuery::Nested::depth()",
            ),
            ("an assignment operator", "ListNode::operator=()"),
            ("a compound assignment operator", "ListNode::operator+=()"),
            ("a shift assignment operator", "ListNode::operator<<=()"),
            ("a member after operators", "ListNode::connect()"),
            (
                "a member of a class defined out of line",
                "Client::JsonMessage::store()",
            ),
            ("an out-of-line constructor", "Query::Query()"),
            ("an out-of-line destructor", "Query::~Query()"),
            (
                "an overload's leading parameters",
                "Client::get_input_message_text(td::string text)",
            ),
            ("an operator", "StringBuilder::operator<<()"),
            ("a call operator of a template", "Hash::operator()()"),
            ("a template function", "trim()"),
            ("a function after a macro", "after_a_macro()"),
            ("an enumeration", "Type"),
            ("an enumerator", "Type::Italic"),
            ("an array", "SPACES"),
            ("an alias", "Callback"),
            (
                "a name inside a function",
                "is_valid_language_code in fix_formatted_text()",
            ),
        ];
        for (case, name_text) in cases {
            assert_eq!(
                kind(&resolves(CPP, name_text)),
                "found",
                "{case}: {name_text}"
            );
        }
    }

    #[test]
    fn a_name_fails_where_the_source_does_not_declare_it() {
        let cases = [
            ("an absent name", "missing_function()", "NoName"),
            (
                "a member under another class",
                "JsonOneChar::send()",
                "NoName",
            ),
            ("a name a body only calls", "call_only_here()", "NoName"),
            ("a name in a string", "not_declared()", "NoName"),
            (
                "parameters no overload has",
                "Client::get_input_message_text(int text)",
                "NoOverload",
            ),
            (
                "a name the function does not hold",
                "missing in fix_formatted_text()",
                "NotInFunction",
            ),
            (
                "a function the file lacks",
                "code in missing_function()",
                "NoName",
            ),
        ];
        for (case, name_text, expected) in cases {
            assert_eq!(
                kind(&resolves(CPP, name_text)),
                expected,
                "{case}: {name_text}"
            );
        }
    }

    #[test]
    fn a_tl_scheme_declares_its_constructors_and_types() {
        let scheme = concat!(
            "//@description A text with entities\n",
            "formattedText text:string entities:vector<textEntity> = FormattedText;\n",
            "---functions---\n",
            "parseTextEntities text:string parse_mode:TextParseMode = FormattedText;\n",
        );
        let declarations = Declarations::of_tl(scheme);

        for name_text in ["formattedText", "FormattedText", "parseTextEntities()"] {
            let name = name(name_text).unwrap_or_else(|| panic!("{name_text} reads as a name"));
            assert_eq!(kind(&declarations.find(&name)), "found", "{name_text}");
        }
    }
}
