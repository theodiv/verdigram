mod tdlib;
mod tdutils;

use std::fs;
use std::path::Path;

use crate::tdutils::json_builder::JsonValue;

const CHECKOUT: &str = "tests/data/telegram_bot_api";

/// Returns a file of the pinned TDLib, or `None` where the clone holds no
/// checkout to read it from.
pub(crate) fn pinned_source(path: &str) -> Option<String> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join(CHECKOUT);
    if !checkout.join(".git").exists() {
        eprintln!(
            "{path} goes unchecked: '{}' holds no checkout",
            checkout.display()
        );
        return None;
    }
    let file = checkout.join("td").join(path);
    Some(fs::read_to_string(&file).unwrap_or_else(|err| panic!("{}: {err}", file.display())))
}

/// Writes `value` as upstream's encoder does, without spaces and each string
/// escaped (tdutils/td/utils/JsonBuilder.h, json_encode();
/// tdutils/td/utils/JsonBuilder.cpp,
/// operator<<(StringBuilder &sb, const JsonString &val)).
pub(crate) fn json_encode(value: &JsonValue) -> Vec<u8> {
    let mut result = Vec::new();
    store(value, &mut result);
    result
}

fn store(value: &JsonValue, result: &mut Vec<u8>) {
    match value {
        JsonValue::Null => result.extend_from_slice(b"null"),
        JsonValue::Number(number) => result.extend_from_slice(number),
        JsonValue::Boolean(true) => result.extend_from_slice(b"true"),
        JsonValue::Boolean(false) => result.extend_from_slice(b"false"),
        JsonValue::String(string) => store_string(string, result),
        JsonValue::Array(array) => {
            result.push(b'[');
            for (index, value) in array.iter().enumerate() {
                if index > 0 {
                    result.push(b',');
                }
                store(value, result);
            }
            result.push(b']');
        }
        JsonValue::Object(object) => {
            result.push(b'{');
            let mut is_first = true;
            object.foreach(|name, value| {
                if !is_first {
                    result.push(b',');
                }
                is_first = false;
                store_string(name, result);
                result.push(b':');
                store(value, result);
            });
            result.push(b'}');
        }
    }
}

fn store_string(str: &[u8], result: &mut Vec<u8>) {
    let str = std::str::from_utf8(str).expect("a string in UTF-8");
    result.push(b'"');
    for c in str.chars() {
        match c {
            '"' => result.extend_from_slice(b"\\\""),
            '\\' => result.extend_from_slice(b"\\\\"),
            '\u{8}' => result.extend_from_slice(b"\\b"),
            '\u{c}' => result.extend_from_slice(b"\\f"),
            '\n' => result.extend_from_slice(b"\\n"),
            '\r' => result.extend_from_slice(b"\\r"),
            '\t' => result.extend_from_slice(b"\\t"),
            '\0'..='\u{1f}' | '\u{80}'.. => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    result.extend_from_slice(format!("\\u{unit:04x}").as_bytes());
                }
            }
            _ => result.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    result.push(b'"');
}
