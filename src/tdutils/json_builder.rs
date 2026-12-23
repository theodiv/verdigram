// Ported from tdutils/td/utils/JsonBuilder.h and
// tdutils/td/utils/JsonBuilder.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use std::mem;

use crate::runtime::Signed;
use crate::tdutils::parser::Parser;
use crate::tdutils::status::{Result, Status};
use crate::tdutils::strings::{hex_to_int, to_integer_safe};
use crate::tdutils::utf8::append_utf8_character_unsafe;

// Ported from tdutils/td/utils/JsonBuilder.h, JsonValueType.
#[derive(PartialEq)]
#[cfg_attr(test, derive(Clone, Copy, Debug))]
pub(crate) enum JsonValueType {
    Null,
    Number,
    Boolean,
    String,
    Array,
    Object,
}

// Ported from tdutils/td/utils/JsonBuilder.h, JsonArray.
type JsonArray = Vec<JsonValue>;

// Ported from tdutils/td/utils/JsonBuilder.h, JsonObject.
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct JsonObject {
    field_values: Vec<(Vec<u8>, JsonValue)>,
}

// Ported from tdutils/td/utils/JsonBuilder.h, JsonValue, without its encoding.
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum JsonValue {
    #[default]
    Null,
    Number(Vec<u8>),
    Boolean(
        #[cfg_attr(
            not(test),
            expect(
                dead_code,
                reason = "only the tests read it, since no ported getter reads a boolean"
            )
        )]
        bool,
    ),
    String(Vec<u8>),
    Array(JsonArray),
    Object(JsonObject),
}

impl JsonValue {
    // Ported from tdutils/td/utils/JsonBuilder.h, JsonValue::type().
    pub(crate) fn r#type(&self) -> JsonValueType {
        match self {
            Self::Null => JsonValueType::Null,
            Self::Number(_) => JsonValueType::Number,
            Self::Boolean(_) => JsonValueType::Boolean,
            Self::String(_) => JsonValueType::String,
            Self::Array(_) => JsonValueType::Array,
            Self::Object(_) => JsonValueType::Object,
        }
    }
}

// Ported from tdutils/td/utils/JsonBuilder.h, json_decode().
pub(crate) fn json_decode(json: &[u8]) -> Result<JsonValue> {
    let mut parser = Parser::new(json);
    const DEFAULT_MAX_DEPTH: i32 = 100;
    let result = do_json_decode(&mut parser, DEFAULT_MAX_DEPTH);
    if result.is_ok() {
        parser.skip_whitespaces();
        if !parser.empty() {
            return Err(Status::error(0, "Expected string end"));
        }
    }
    result
}

// Ported from tdutils/td/utils/JsonBuilder.cpp, json_string_decode().
pub(crate) fn json_string_decode(parser: &mut Parser<'_>) -> Result<Vec<u8>> {
    if !parser.try_skip_char(b'"') {
        return Err(Status::error(0, "Opening '\"' expected"));
    }
    let data = parser.data();
    let mut cur_src: usize = 0;
    let mut result = Vec::new();

    loop {
        let Some(&c) = data.get(cur_src) else {
            return Err(Status::error(0, "Closing '\"' not found"));
        };
        if c == b'"' {
            parser.advance(cur_src.wrapping_add(1));
            return Ok(result);
        }
        if c == b'\\' {
            cur_src = cur_src.wrapping_add(1);
            let Some(&c) = data.get(cur_src) else {
                return Err(Status::error(0, "Closing '\"' not found"));
            };
            match c {
                b'b' => {
                    result.push(b'\x08');
                    cur_src = cur_src.wrapping_add(1);
                }
                b'f' => {
                    result.push(b'\x0c');
                    cur_src = cur_src.wrapping_add(1);
                }
                b'n' => {
                    result.push(b'\n');
                    cur_src = cur_src.wrapping_add(1);
                }
                b'r' => {
                    result.push(b'\r');
                    cur_src = cur_src.wrapping_add(1);
                }
                b't' => {
                    result.push(b'\t');
                    cur_src = cur_src.wrapping_add(1);
                }
                b'u' => {
                    cur_src = cur_src.wrapping_add(1);
                    let Some(digits) = data.get(cur_src..cur_src.wrapping_add(4)) else {
                        return Err(Status::error(0, "\\u has less than 4 symbols"));
                    };
                    let mut num: u32 = 0;
                    for &c in digits {
                        let d = hex_to_int(c);
                        if d == 16 {
                            return Err(Status::error(0, "Invalid \\u -- not hex digit"));
                        }
                        num = num.wrapping_mul(16).wrapping_add(d.unsigned_abs());
                        cur_src = cur_src.wrapping_add(1);
                    }
                    if 0xD7FF < num && num < 0xE000 {
                        if let Some([b'\\', b'u', digits @ ..]) =
                            data.get(cur_src..cur_src.wrapping_add(6))
                        {
                            cur_src = cur_src.wrapping_add(2);
                            let mut new_num: i32 = 0;
                            for &c in digits {
                                let d = hex_to_int(c);
                                if d == 16 {
                                    return Err(Status::error(0, "Invalid \\u -- not hex digit"));
                                }
                                new_num = new_num.wrapping_mul(16).wrapping_add(d);
                                cur_src = cur_src.wrapping_add(1);
                            }
                            if 0xD7FF < new_num && new_num < 0xE000 {
                                num = (((num & 0x3FF) << 10) | (new_num.unsigned_abs() & 0x3FF))
                                    .wrapping_add(0x10000);
                            } else {
                                cur_src = cur_src.wrapping_sub(6);
                            }
                        }
                    }

                    append_utf8_character_unsafe(&mut result, num);
                }
                _ => {
                    result.push(c);
                    cur_src = cur_src.wrapping_add(1);
                }
            }
        } else {
            result.push(c);
            cur_src = cur_src.wrapping_add(1);
        }
    }
}

// Ported from tdutils/td/utils/JsonBuilder.cpp, do_json_decode().
fn do_json_decode(parser: &mut Parser<'_>, max_depth: i32) -> Result<JsonValue> {
    if max_depth < 0 {
        return Err(Status::error(0, "Too big object depth"));
    }

    parser.skip_whitespaces();
    match parser.peek_char() {
        b'f' => {
            if parser.try_skip(b"false") {
                return Ok(JsonValue::Boolean(false));
            }
            Err(Status::error(0, "Token starts with 'f' -- false expected"))
        }
        b't' => {
            if parser.try_skip(b"true") {
                return Ok(JsonValue::Boolean(true));
            }
            Err(Status::error(0, "Token starts with 't' -- true expected"))
        }
        b'n' => {
            if parser.try_skip(b"null") {
                return Ok(JsonValue::Null);
            }
            Err(Status::error(0, "Token starts with 'n' -- null expected"))
        }
        b'"' => {
            let slice = json_string_decode(parser)?;
            Ok(JsonValue::String(slice))
        }
        b'[' => {
            parser.skip(b'[');
            parser.skip_whitespaces();
            let mut res = Vec::new();
            if parser.try_skip_char(b']') {
                return Ok(JsonValue::Array(res));
            }
            loop {
                if parser.empty() {
                    return Err(Status::error(0, "Unexpected string end"));
                }
                let value = do_json_decode(parser, max_depth.wrapping_sub(1))?;
                res.push(value);

                parser.skip_whitespaces();
                if parser.try_skip_char(b']') {
                    break;
                }
                if parser.try_skip_char(b',') {
                    parser.skip_whitespaces();
                    continue;
                }
                if parser.empty() {
                    return Err(Status::error(0, "Unexpected string end"));
                }
                return Err(Status::error(
                    0,
                    "Unexpected symbol while parsing JSON Array",
                ));
            }
            Ok(JsonValue::Array(res))
        }
        b'{' => {
            parser.skip(b'{');
            parser.skip_whitespaces();
            if parser.try_skip_char(b'}') {
                return Ok(JsonValue::Object(JsonObject::default()));
            }
            let mut field_values = Vec::new();
            loop {
                if parser.empty() {
                    return Err(Status::error(0, "Unexpected string end"));
                }
                let field = json_string_decode(parser)?;
                parser.skip_whitespaces();
                if !parser.try_skip_char(b':') {
                    return Err(Status::error(0, "':' expected"));
                }
                let value = do_json_decode(parser, max_depth.wrapping_sub(1))?;
                field_values.push((field, value));

                parser.skip_whitespaces();
                if parser.try_skip_char(b'}') {
                    break;
                }
                if parser.try_skip_char(b',') {
                    parser.skip_whitespaces();
                    continue;
                }
                if parser.empty() {
                    return Err(Status::error(0, "Unexpected string end"));
                }
                return Err(Status::error(
                    0,
                    "Unexpected symbol while parsing JSON Object",
                ));
            }
            Ok(JsonValue::Object(JsonObject::new(field_values)))
        }
        b'-' | b'+' | b'.' | b'0'..=b'9' => {
            let num = parser.read_while(|c| {
                c == b'-' || c.is_ascii_digit() || c == b'e' || c == b'E' || c == b'+' || c == b'.'
            });
            Ok(JsonValue::Number(num.to_vec()))
        }
        0 => Err(Status::error(0, "Unexpected string end")),
        _ => {
            let next = parser.peek_char();
            if 0 < next && next < 127 {
                Err(Status::error(
                    0,
                    [b"Unexpected symbol '".as_slice(), &[next], b"'"].concat(),
                ))
            } else {
                Err(Status::error(0, "Unexpected symbol"))
            }
        }
    }
}

impl JsonValue {
    // Ported from tdutils/td/utils/JsonBuilder.cpp, JsonValue::get_type_name().
    fn get_type_name(r#type: JsonValueType) -> &'static [u8] {
        match r#type {
            JsonValueType::Null => b"Null",
            JsonValueType::Number => b"Number",
            JsonValueType::Boolean => b"Boolean",
            JsonValueType::String => b"String",
            JsonValueType::Array => b"Array",
            JsonValueType::Object => b"Object",
        }
    }
}

impl JsonObject {
    // Ported from tdutils/td/utils/JsonBuilder.cpp,
    // JsonObject::JsonObject(vector<std::pair<Slice, JsonValue>> &&field_values).
    fn new(field_values: Vec<(Vec<u8>, JsonValue)>) -> Self {
        Self { field_values }
    }

    // Ported from tdutils/td/utils/JsonBuilder.cpp,
    // JsonObject::extract_required_field().
    pub(crate) fn extract_required_field(
        &mut self,
        name: &[u8],
        r#type: JsonValueType,
    ) -> Result<JsonValue> {
        for field_value in &mut self.field_values {
            if field_value.0 == name {
                if r#type != JsonValueType::Null && field_value.1.r#type() != r#type {
                    return Err(Status::error(
                        400,
                        [
                            b"Field \"".as_slice(),
                            name,
                            b"\" must be of type ",
                            JsonValue::get_type_name(r#type),
                        ]
                        .concat(),
                    ));
                }

                return Ok(mem::take(&mut field_value.1));
            }
        }
        Err(Status::error(
            400,
            [b"Can't find field \"".as_slice(), name, b"\""].concat(),
        ))
    }

    // Ported from tdutils/td/utils/JsonBuilder.cpp, JsonObject::get_field().
    fn get_field(&self, name: &[u8]) -> Option<&JsonValue> {
        for field_value in &self.field_values {
            if field_value.0 == name {
                return Some(&field_value.1);
            }
        }
        None
    }
}

// Ported from tdutils/td/utils/JsonBuilder.cpp, get_integer_field().
fn get_integer_field<T: Signed>(name: &[u8], value: &[u8]) -> Result<T> {
    let r_int = to_integer_safe::<T>(value);
    if let Ok(int) = r_int {
        return Ok(int);
    }
    Err(Status::error(
        400,
        [b"Field \"".as_slice(), name, b"\" must be a valid Number"].concat(),
    ))
}

impl JsonObject {
    // Ported from tdutils/td/utils/JsonBuilder.cpp,
    // JsonObject::get_required_int_field().
    pub(crate) fn get_required_int_field(&self, name: &[u8]) -> Result<i32> {
        let value = self.get_field(name);
        if let Some(value) = value {
            if let JsonValue::String(string) = value {
                return get_integer_field::<i32>(name, string);
            }
            if let JsonValue::Number(number) = value {
                return get_integer_field::<i32>(name, number);
            }
            return Err(Status::error(
                400,
                [b"Field \"".as_slice(), name, b"\" must be a Number"].concat(),
            ));
        }
        Err(Status::error(
            400,
            [b"Can't find field \"".as_slice(), name, b"\""].concat(),
        ))
    }

    // Ported from tdutils/td/utils/JsonBuilder.cpp,
    // JsonObject::get_required_long_field().
    pub(crate) fn get_required_long_field(&self, name: &[u8]) -> Result<i64> {
        let value = self.get_field(name);
        if let Some(value) = value {
            if let JsonValue::String(string) = value {
                return get_integer_field::<i64>(name, string);
            }
            if let JsonValue::Number(number) = value {
                return get_integer_field::<i64>(name, number);
            }
            return Err(Status::error(
                400,
                [b"Field \"".as_slice(), name, b"\" must be a Number"].concat(),
            ));
        }
        Err(Status::error(
            400,
            [b"Can't find field \"".as_slice(), name, b"\""].concat(),
        ))
    }

    // Ported from tdutils/td/utils/JsonBuilder.cpp,
    // JsonObject::get_optional_string_field().
    pub(crate) fn get_optional_string_field(
        &self,
        name: &[u8],
        default_value: Vec<u8>,
    ) -> Result<Vec<u8>> {
        let value = self.get_field(name);
        if let Some(value) = value {
            if let JsonValue::String(string) = value {
                return Ok(string.clone());
            }
            if let JsonValue::Number(number) = value {
                return Ok(number.clone());
            }
            return Err(Status::error(
                400,
                [b"Field \"".as_slice(), name, b"\" must be of type String"].concat(),
            ));
        }
        Ok(default_value)
    }

    // Ported from tdutils/td/utils/JsonBuilder.cpp,
    // JsonObject::get_required_string_field().
    pub(crate) fn get_required_string_field(&self, name: &[u8]) -> Result<Vec<u8>> {
        let value = self.get_field(name);
        if let Some(value) = value {
            if let JsonValue::String(string) = value {
                return Ok(string.clone());
            }
            if let JsonValue::Number(number) = value {
                return Ok(number.clone());
            }
            return Err(Status::error(
                400,
                [b"Field \"".as_slice(), name, b"\" must be of type String"].concat(),
            ));
        }
        Err(Status::error(
            400,
            [b"Can't find field \"".as_slice(), name, b"\""].concat(),
        ))
    }

    // Ported from tdutils/td/utils/JsonBuilder.cpp, JsonObject::foreach().
    // Only the tests call it, since the port leaves out each function that does
    // upstream.
    #[cfg(test)]
    pub(crate) fn foreach(&self, mut callback: impl FnMut(&[u8], &JsonValue)) {
        for field_value in &self.field_values {
            callback(&field_value.0, &field_value.1);
        }
    }
}

#[cfg(test)]
mod tests;
