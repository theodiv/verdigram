use std::error;
use std::fmt;

use verdigram::Verdict;

/// The part of a verdict the reference answers with.
#[derive(Debug, PartialEq)]
pub(crate) enum Answer {
    Accepted {
        text: String,
    },
    Refused {
        error_code: i64,
        description: String,
    },
}

impl Answer {
    pub(crate) fn of_verdict(verdict: &Verdict) -> Self {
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

    /// Reads the reference's line, without its line feed: an acceptance
    /// holding no entity or a refusal, each with its keys in the order the
    /// server writes them.
    pub(crate) fn of_line(line: &[u8]) -> Result<Self, LineError> {
        let mut reader = Reader { bytes: line, at: 0 };
        let value = reader.value()?;
        if reader.at != line.len() {
            return Err(reader.unexpected("the line's end"));
        }

        let Json::Object(fields) = value else {
            return Err(LineError::NoObject);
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
            [
                ("ok", Json::Bool(true)),
                ("text", Json::String(_)),
                ("entities", Json::Array(entities)),
            ] => Err(LineError::Entities {
                count: entities.len(),
            }),
            // The keys alone, since a value can hold a whole text.
            _ => Err(LineError::Keys {
                keys: fields.iter().map(|(key, _)| (*key).to_owned()).collect(),
            }),
        }
    }

    /// Returns the answer's form cut to a length a failure's message can show.
    pub(crate) fn excerpt(&self) -> String {
        let text = format!("{self:?}");
        match text.char_indices().nth(200) {
            Some((end, _)) => format!("{}…", &text[..end]),
            None => text,
        }
    }
}

#[derive(Debug)]
pub(crate) enum LineError {
    Syntax { at: usize, wanted: String },
    NoObject,
    Entities { count: usize },
    Keys { keys: Vec<String> },
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { at, wanted } => write!(f, "{wanted} expected at byte {at}"),
            Self::NoObject => f.write_str("the line holds no object"),
            Self::Entities { count } => {
                write!(f, "the line accepts the text with {count} entities")
            }
            Self::Keys { keys } => {
                write!(f, "the line holds another object, of the keys {keys:?}")
            }
        }
    }
}

impl error::Error for LineError {}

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
    fn value(&mut self) -> Result<Json, LineError> {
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

    fn object(&mut self) -> Result<Json, LineError> {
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

    fn array(&mut self) -> Result<Json, LineError> {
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

    fn string(&mut self) -> Result<String, LineError> {
        self.expect(b'"')?;
        let mut text = String::new();
        loop {
            let byte = *self
                .bytes
                .get(self.at)
                .ok_or_else(|| self.unexpected("a string's end"))?;
            // The reference escapes each character past ASCII.
            if !byte.is_ascii() {
                return Err(self.unexpected("an ASCII byte"));
            }
            self.at += 1;
            match byte {
                b'"' => break,
                b'\\' => text.push(self.escape()?),
                _ => text.push(char::from(byte)),
            }
        }
        Ok(text)
    }

    /// Reads an escape after its backslash, a UTF-16 surrogate pair as one
    /// character.
    fn escape(&mut self) -> Result<char, LineError> {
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

    fn code_unit(&mut self) -> Result<u16, LineError> {
        let digits = self
            .bytes
            .get(self.at..self.at + 4)
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u16::from_str_radix(digits, 16).ok())
            .ok_or_else(|| self.unexpected("four hexadecimal digits"))?;
        self.at += 4;
        Ok(digits)
    }

    fn number(&mut self) -> Result<Json, LineError> {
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

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, LineError> {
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

    fn expect(&mut self, byte: u8) -> Result<(), LineError> {
        if self.next_is(byte) {
            Ok(())
        } else {
            Err(self.unexpected(&format!("'{}'", char::from(byte))))
        }
    }

    fn unexpected(&self, wanted: &str) -> LineError {
        LineError::Syntax {
            at: self.at,
            wanted: wanted.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use verdigram::{Method, Request, check};

    #[test]
    fn an_acceptances_line_reads_as_its_text_with_each_escape_decoded() {
        let line = br#"{"ok":true,"text":"\"\\\/\b\f\n\r\t\u00e9\ud83d\ude00a","entities":[]}"#;

        let answer = Answer::of_line(line).expect("an acceptance");

        assert_eq!(
            answer,
            Answer::Accepted {
                text: "\"\\/\u{8}\u{c}\n\r\t\u{e9}\u{1f600}a".to_owned()
            }
        );
    }

    #[test]
    fn a_refusals_line_reads_as_its_code_and_its_description() {
        let line =
            br#"{"ok":false,"error_code":400,"description":"Bad Request: text is too long"}"#;

        let answer = Answer::of_line(line).expect("a refusal");

        assert_eq!(
            answer,
            Answer::Refused {
                error_code: 400,
                description: "Bad Request: text is too long".to_owned()
            }
        );
    }

    #[test]
    fn a_line_that_holds_neither_answer_fails_naming_why() {
        type Case = (&'static str, &'static [u8], fn(&LineError) -> bool);
        let cases: [Case; 8] = [
            (
                "an acceptance with an entity",
                br#"{"ok":true,"text":"a","entities":[{}]}"#,
                |err| matches!(err, LineError::Entities { count: 1 }),
            ),
            (
                "keys in another order",
                br#"{"text":"a","ok":true,"entities":[]}"#,
                |err| matches!(err, LineError::Keys { keys } if *keys == ["text", "ok", "entities"]),
            ),
            (
                "a byte after the object",
                br#"{"ok":true,"text":"a","entities":[]} "#,
                |err| matches!(err, LineError::Syntax { at: 36, .. }),
            ),
            (
                "a line feed after the object",
                b"{\"ok\":true,\"text\":\"a\",\"entities\":[]}\n",
                |err| matches!(err, LineError::Syntax { at: 36, .. }),
            ),
            (
                "a high surrogate alone",
                br#"{"ok":true,"text":"\ud83d","entities":[]}"#,
                |err| matches!(err, LineError::Syntax { at: 25, .. }),
            ),
            ("a string left open", br#"{"ok":true,"text":"a"#, |err| {
                matches!(err, LineError::Syntax { at: 20, .. })
            }),
            (
                "a byte past ASCII in a string",
                b"{\"ok\":true,\"text\":\"\xc3\xa9\",\"entities\":[]}",
                |err| matches!(err, LineError::Syntax { at: 19, .. }),
            ),
            ("no object", b"[]", |err| matches!(err, LineError::NoObject)),
        ];
        for (case, line, expected) in cases {
            let err = Answer::of_line(line).expect_err(case);

            assert!(expected(&err), "{case}: {err:?}");
        }
    }

    #[test]
    fn a_verdict_reads_as_the_answer_the_reference_gives_it() {
        for (case, field, expected) in [
            (
                "an accepted text",
                b"  Hello  ".as_slice(),
                Answer::Accepted {
                    text: "Hello".to_owned(),
                },
            ),
            (
                "a refused text",
                b"",
                Answer::Refused {
                    error_code: 400,
                    description: "Bad Request: message text is empty".to_owned(),
                },
            ),
        ] {
            let verdict = check(&Request::new(Method::SendMessage, field));

            assert_eq!(Answer::of_verdict(&verdict), expected, "{case}");
        }
    }

    #[test]
    fn an_excerpt_keeps_the_first_200_characters_of_the_answers_form() {
        let answer = Answer::Accepted {
            text: "a".repeat(300),
        };

        let excerpt = answer.excerpt();

        assert_eq!(excerpt.chars().count(), 201);
        assert!(excerpt.starts_with("Accepted { text: \"aaa"));
        assert!(excerpt.ends_with('…'));
    }
}
