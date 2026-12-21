use std::path::Path;

use verdigram::{Method, Request, Verdict, check};

use crate::support::corpus;
use crate::support::errors::report;

/// The part of a verdict the reference answers with.
#[derive(Debug, PartialEq)]
enum Answer {
    Accepted {
        text: String,
    },
    Refused {
        error_code: i64,
        description: String,
    },
}

impl Answer {
    fn of_verdict(verdict: &Verdict) -> Self {
        match verdict {
            Verdict::Accepted(accepted) => Self::Accepted {
                text: accepted.text().to_owned(),
            },
            Verdict::Refused(refused) => Self::Refused {
                error_code: refused.error_code().into(),
                description: refused.description().to_owned(),
            },
        }
    }

    /// Reads the reference's line, an acceptance holding no entity or a
    /// refusal, each with its keys in the order the server writes them.
    fn of_line(line: &[u8]) -> Result<Self, String> {
        let line = line
            .strip_suffix(b"\n")
            .ok_or("the line ends without a line feed")?;
        let mut reader = Reader { bytes: line, at: 0 };
        let value = reader.value()?;
        if reader.at != line.len() {
            return Err(reader.unexpected("the line's end"));
        }

        let Json::Object(fields) = value else {
            return Err("the line holds no object".to_owned());
        };
        let fields: Vec<_> = fields
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .collect();
        match fields.as_slice() {
            [
                ("ok", Json::Bool(true)),
                ("text", Json::String(text)),
                ("entities", Json::Array(entities)),
            ] if entities.is_empty() => Ok(Self::Accepted { text: text.clone() }),
            [
                ("ok", Json::Bool(false)),
                ("error_code", Json::Number(error_code)),
                ("description", Json::String(description)),
            ] => Ok(Self::Refused {
                error_code: *error_code,
                description: description.clone(),
            }),
            _ => Err(format!("the line holds another object: {fields:?}")),
        }
    }
}

/// A value of the JSON the reference writes, which holds no null and no
/// fraction.
#[derive(Debug)]
enum Json {
    Bool(bool),
    Number(i64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// Reads JSON as the reference writes it, with no space between its tokens.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn value(&mut self) -> Result<Json, String> {
        match self.bytes.get(self.at) {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string().map(Json::String),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(self.unexpected("a value")),
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.expect(b'{')?;
        let mut fields = Vec::new();
        if !self.next_is(b'}') {
            loop {
                let key = self.string()?;
                self.expect(b':')?;
                fields.push((key, self.value()?));
                if !self.next_is(b',') {
                    break;
                }
            }
            self.expect(b'}')?;
        }
        Ok(Json::Object(fields))
    }

    fn array(&mut self) -> Result<Json, String> {
        self.expect(b'[')?;
        let mut values = Vec::new();
        if !self.next_is(b']') {
            loop {
                values.push(self.value()?);
                if !self.next_is(b',') {
                    break;
                }
            }
            self.expect(b']')?;
        }
        Ok(Json::Array(values))
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut bytes = Vec::new();
        loop {
            let byte = *self
                .bytes
                .get(self.at)
                .ok_or_else(|| self.unexpected("a string's end"))?;
            self.at += 1;
            match byte {
                b'"' => break,
                b'\\' => {
                    let c = self.escape()?;
                    bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                _ => bytes.push(byte),
            }
        }
        String::from_utf8(bytes).map_err(|_| "a string that is not UTF-8".to_owned())
    }

    /// Reads an escape after its backslash, a UTF-16 surrogate pair as one
    /// character.
    fn escape(&mut self) -> Result<char, String> {
        let byte = *self
            .bytes
            .get(self.at)
            .ok_or_else(|| self.unexpected("an escape"))?;
        self.at += 1;
        let unit = match byte {
            b'"' => return Ok('"'),
            b'\\' => return Ok('\\'),
            b'/' => return Ok('/'),
            b'b' => return Ok('\u{8}'),
            b'f' => return Ok('\u{c}'),
            b'n' => return Ok('\n'),
            b'r' => return Ok('\r'),
            b't' => return Ok('\t'),
            b'u' => self.code_unit()?,
            _ => return Err(self.unexpected("an escape")),
        };
        let code_point = if (0xd800..0xdc00).contains(&unit) {
            self.expect(b'\\')?;
            self.expect(b'u')?;
            let low = self.code_unit()?;
            if !(0xdc00..0xe000).contains(&low) {
                return Err(self.unexpected("a low surrogate"));
            }
            0x10000 + ((u32::from(unit) - 0xd800) << 10) + (u32::from(low) - 0xdc00)
        } else {
            u32::from(unit)
        };
        char::from_u32(code_point).ok_or_else(|| self.unexpected("a character"))
    }

    fn code_unit(&mut self) -> Result<u16, String> {
        let digits = self
            .bytes
            .get(self.at..self.at + 4)
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u16::from_str_radix(digits, 16).ok())
            .ok_or_else(|| self.unexpected("four hexadecimal digits"))?;
        self.at += 4;
        Ok(digits)
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.at;
        self.next_is(b'-');
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .ok()
            .and_then(|number| number.parse().ok())
            .map(Json::Number)
            .ok_or_else(|| self.unexpected("a number"))
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if !self.bytes[self.at..].starts_with(word.as_bytes()) {
            return Err(self.unexpected(word));
        }
        self.at += word.len();
        Ok(value)
    }

    fn next_is(&mut self, byte: u8) -> bool {
        let is = self.bytes.get(self.at) == Some(&byte);
        if is {
            self.at += 1;
        }
        is
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.next_is(byte) {
            Ok(())
        } else {
            Err(self.unexpected(&format!("'{}'", char::from(byte))))
        }
    }

    fn unexpected(&self, wanted: &str) -> String {
        format!("{wanted} expected at byte {}", self.at)
    }
}

/// Returns `answer`'s form cut to a length a failure's message can show.
fn excerpt(answer: &Answer) -> String {
    let text = format!("{answer:?}");
    match text.char_indices().nth(200) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[test]
fn check_gives_each_case_of_the_corpus_the_verdict_the_reference_recorded() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases = corpus::read(package).unwrap_or_else(|err| panic!("{}", report(&err)));
    assert!(!cases.is_empty(), "the corpus holds no case");

    let mut differing = Vec::new();
    for case in &cases {
        let method: Method = case
            .method
            .parse()
            .unwrap_or_else(|err| panic!("{}: {}", case.name, report(&err)));
        let recorded =
            Answer::of_line(&case.verdict).unwrap_or_else(|err| panic!("{}: {err}", case.name));
        let given = Answer::of_verdict(&check(&Request::new(method, &case.field)));
        if given != recorded {
            differing.push(format!(
                "{}: check gives {}, the reference {}",
                case.name,
                excerpt(&given),
                excerpt(&recorded)
            ));
        }
    }
    assert!(
        differing.is_empty(),
        "{} of {} cases differ:\n{}",
        differing.len(),
        cases.len(),
        differing.join("\n")
    );
}
