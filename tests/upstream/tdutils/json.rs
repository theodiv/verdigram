// Ported from tdutils/test/json.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdutils::json_builder::{self, JsonValue, JsonValueType, json_decode};
use crate::tdutils::parser::Parser;
use crate::upstream::json_encode;

// Ported from tdutils/test/json.cpp, decode_encode().
fn decode_encode(str: &str, result: &str) {
    let value = json_decode(str.as_bytes()).expect(str);
    let new_str = json_encode(&value);
    let result = if result.is_empty() { str } else { result };
    assert_eq!(result.as_bytes(), new_str, "{str}");
}

// Ported from tdutils/test/json.cpp, TEST(JSON, array), without its
// JsonBuilder.
#[test]
fn json_array() {
    decode_encode("[\"Hello\",-123]", "");
}

// Ported from tdutils/test/json.cpp, TEST(JSON, object), without its
// JsonBuilder.
#[test]
fn json_object() {
    decode_encode("{\"key\":\"value\",\"1\":2}", "");
}

// Ported from tdutils/test/json.cpp, TEST(JSON, nested), without its
// JsonBuilder.
#[test]
fn json_nested() {
    decode_encode("[1,[2],3]", "");
}

// Ported from tdutils/test/json.cpp, TEST(JSON, kphp).
#[test]
fn json_kphp() {
    decode_encode("[]", "");
    decode_encode("[[]]", "");
    decode_encode("{}", "");
    decode_encode("{}", "");
    decode_encode("\"\\n\"", "");
    decode_encode(
        concat!(
            "\"",
            "some long string \\t \\r \\\\ \\n \\f \\\" ",
            "\\u1234",
            "\""
        ),
        "",
    );
    decode_encode(
        concat!(
            "{\"keyboard\":[[\"\\u2022 abcdefg\"],[\"\\u2022 hijklmnop\"],[\"\\u2022 ",
            "qrstuvwxyz\"]],\"one_time_keyboard\":true}"
        ),
        "",
    );
    decode_encode(
        concat!(
            "  \n   {  \"keyboard\"  : \n  [[  \"\\u2022 abcdefg\"  ]  , \n [  ",
            "\"\\u2022 hijklmnop\" \n ],[  \n \"\\u2022 ",
            "qrstuvwxyz\"]], \n  \"one_time_keyboard\"\n:\ntrue\n}\n   \n"
        ),
        concat!(
            "{\"keyboard\":[[\"\\u2022 abcdefg\"],[\"\\u2022 hijklmnop\"],[\"\\u2022 ",
            "qrstuvwxyz\"]],\"one_time_keyboard\":true}"
        ),
    );
}

// Ported from tdutils/test/json.cpp, TEST(JSON, json_object_get_field), without
// its checks of the functions the port leaves out.
#[test]
fn json_json_object_get_field() {
    let encoded_object = concat!(
        "{\"null\":null,\"bool\":true,\"int\":\"1\",\"int2\":2,",
        "\"long\":\"123456789012\",\"long2\":2123456789012,",
        "\"double\":12345678901.1,\"string\":\"string\",\"string2\":12345e+1,",
        "\"array\":[],\"object\":{}}"
    );

    {
        let value = json_decode(encoded_object.as_bytes()).expect("an object");
        let JsonValue::Object(mut object) = value else {
            panic!("{value:?} is no object");
        };
        assert!(
            object
                .extract_required_field(b"long", JsonValueType::Number)
                .is_err()
        );
        assert!(
            object
                .extract_required_field(b"long", JsonValueType::Number)
                .is_err()
        );
        assert!(
            object
                .extract_required_field(b"long2", JsonValueType::Number)
                .is_ok()
        );
        assert!(
            object
                .extract_required_field(b"long2", JsonValueType::Number)
                .is_err()
        );
        assert!(
            object
                .extract_required_field(b"long3", JsonValueType::Number)
                .is_err()
        );
        assert!(
            object
                .extract_required_field(b"long3", JsonValueType::Null)
                .is_err()
        );
        assert_eq!(
            object
                .extract_required_field(b"long", JsonValueType::String)
                .ok(),
            Some(JsonValue::String(b"123456789012".to_vec()))
        );
        assert!(
            object
                .extract_required_field(b"long", JsonValueType::Number)
                .is_err()
        );
        assert_eq!(
            object
                .extract_required_field(b"long", JsonValueType::Null)
                .ok()
                .map(|value| value.r#type()),
            Some(JsonValueType::Null)
        );
    }

    let value = json_decode(encoded_object.as_bytes()).expect("an object");
    let JsonValue::Object(object) = value else {
        panic!("{value:?} is no object");
    };

    assert_eq!(object.get_required_int_field(b"int").ok(), Some(1));
    assert_eq!(object.get_required_int_field(b"int2").ok(), Some(2));
    assert!(object.get_required_int_field(b"int5").is_err());

    assert_eq!(
        object.get_required_long_field(b"long").ok(),
        Some(123456789012)
    );
    assert_eq!(
        object.get_required_long_field(b"long2").ok(),
        Some(2123456789012)
    );
    assert!(object.get_required_long_field(b"long5").is_err());

    assert!(
        object
            .get_optional_string_field(b"null", Vec::new())
            .is_err()
    );
    assert_eq!(
        object.get_optional_string_field(b"string", Vec::new()).ok(),
        Some(b"string".to_vec())
    );
    assert_eq!(
        object.get_optional_string_field(b"string", Vec::new()).ok(),
        Some(b"string".to_vec())
    );
    assert_eq!(
        object.get_required_string_field(b"string").ok(),
        Some(b"string".to_vec())
    );
    assert_eq!(
        object
            .get_optional_string_field(b"string2", Vec::new())
            .ok(),
        Some(b"12345e+1".to_vec())
    );
    assert_eq!(
        object
            .get_optional_string_field(b"string2", Vec::new())
            .ok(),
        Some(b"12345e+1".to_vec())
    );
    assert_eq!(
        object.get_required_string_field(b"string2").ok(),
        Some(b"12345e+1".to_vec())
    );
    assert_eq!(
        object
            .get_optional_string_field(b"string3", Vec::new())
            .ok(),
        Some(Vec::new())
    );
    assert_eq!(
        object
            .get_optional_string_field(b"string4", b"abacaba".to_vec())
            .ok(),
        Some(b"abacaba".to_vec())
    );
    assert!(object.get_required_string_field(b"string5").is_err());
    assert_eq!(
        object.get_optional_string_field(b"int", Vec::new()).ok(),
        Some(b"1".to_vec())
    );
    assert_eq!(
        object.get_optional_string_field(b"int2", Vec::new()).ok(),
        Some(b"2".to_vec())
    );
}

// Ported from tdutils/test/json.cpp, JsonStringDecodeBenchmark, without its
// timing.
fn json_string_decode_benchmark(str: &[u8]) {
    let str = [b"\"".as_slice(), str, b"\""].concat();
    let mut parser = Parser::new(&str);
    let result = json_builder::json_string_decode(&mut parser);
    assert!(result.is_ok(), "{}: {result:?}", str.escape_ascii());
}

// Ported from tdutils/test/json.cpp, TEST(JSON, bench_json_string_decode),
// without its timing.
#[test]
fn json_bench_json_string_decode() {
    json_string_decode_benchmark(&[b'a'; 1000]);
    json_string_decode_benchmark(&[b'\\'; 1000]);
    let mut str = Vec::new();
    for i in 32..128_u8 {
        if i == b'u' {
            continue;
        }
        str.extend_from_slice(b"a\\");
        str.push(i);
    }
    json_string_decode_benchmark(&str);
}

// Ported from tdutils/test/json.cpp, test_string_decode(), without its check
// of json_string_skip().
fn test_string_decode(str: &str, result: &[u8]) {
    let mut parser = Parser::new(str.as_bytes());
    let r_value = json_builder::json_string_decode(&mut parser);
    let value = r_value.expect(str);
    assert!(parser.empty(), "{str}");
    assert_eq!(result, value, "{str}");
}

// Ported from tdutils/test/json.cpp, test_string_decode_error(), without its
// check of json_string_skip().
fn test_string_decode_error(str: &str) {
    let mut parser = Parser::new(str.as_bytes());
    let r_value = json_builder::json_string_decode(&mut parser);
    assert!(r_value.is_err(), "{str}");
}

// Ported from tdutils/test/json.cpp, TEST(JSON, string_decode).
#[test]
fn json_string_decode() {
    test_string_decode("\"\"", b"");
    test_string_decode("\"abacaba\"", b"abacaba");
    test_string_decode(
        concat!(
            "\"\\1\\a\\b\\c\\d\\e\\f\\g\\h\\i\\j\\k\\l\\m\\n\\o\\p\\q\\r\\s\\t\\u00201",
            "\\v\\w\\x\\y\\z\\U\\\"\\\\\\/\\+\\-\""
        ),
        b"1a\x08cde\x0cghijklm\nopq\rs\t 1vwxyzU\"\\/+-",
    );
    test_string_decode(
        "\"\\u0373\\ud7FB\\uD840\\uDC04\\uD840a\\uD840\\u0373\"",
        b"\xCD\xB3\xED\x9F\xBB\xF0\xA0\x80\x84\xed\xa1\x80\x61\xed\xa1\x80\xCD\xB3",
    );

    test_string_decode_error(" \"\"");
    test_string_decode_error("\"");
    test_string_decode_error("\"\\");
    test_string_decode_error("\"\\b'");
    test_string_decode_error("\"\\u\"");
    test_string_decode_error("\"\\u123\"");
    test_string_decode_error("\"\\u123g\"");
    test_string_decode_error("\"\\u123G\"");
    test_string_decode_error("\"\\u123 \"");
    test_string_decode_error("\"\\ug123\"");
    test_string_decode_error("\"\\uG123\"");
    test_string_decode_error("\"\\u 123\"");
    test_string_decode_error("\"\\uD800\\ug123\"");
    test_string_decode_error("\"\\uD800\\u123\"");
}
