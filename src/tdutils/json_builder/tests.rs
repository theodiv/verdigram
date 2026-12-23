use std::fmt;

use super::*;

fn object(json: &[u8]) -> JsonObject {
    let value = json_decode(json).expect("an object");
    let JsonValue::Object(object) = value else {
        panic!("{value:?} is no object");
    };
    object
}

fn refusal<T: fmt::Debug>(result: Result<T>) -> (i32, String) {
    let status = result.expect_err("a refusal");
    (
        status.code(),
        String::from_utf8_lossy(status.message()).into_owned(),
    )
}

fn nested(depth: usize, value: &[u8]) -> Vec<u8> {
    [b"[".repeat(depth), value.to_vec(), b"]".repeat(depth)].concat()
}

#[test]
fn json_decode_refuses_each_malformed_value() {
    let cases: &[(&str, &[u8])] = &[
        ("nothing", b""),
        ("spaces alone", b"   "),
        ("a zero byte", b"\0"),
        ("a zero byte after a value", b"1\0"),
        ("a word that only starts as false", b"fals"),
        ("a word that only starts as true", b"tru"),
        ("a word that only starts as null", b"nul"),
        ("a word that goes on after false", b"falsey"),
        ("a letter", b"x"),
        ("a closing bracket", b"]"),
        ("a control character", b"\x01"),
        ("a delete", b"\x7f"),
        ("a byte past ASCII", b"\x80"),
        ("a form feed before a value", b"\x0c[]"),
        ("a vertical tab before a value", b"\x0b[]"),
        ("an unclosed array", b"[1"),
        ("an unclosed array after a comma", b"[1,"),
        ("an array without a comma", b"[1 2]"),
        ("an array with a trailing comma", b"[1,]"),
        ("an array with a leading comma", b"[,1]"),
        ("an opening brace alone", b"{"),
        ("an unclosed object", b"{\"a\":1"),
        ("an object with a key alone", b"{\"a\""),
        ("an object with a key and a colon alone", b"{\"a\":"),
        ("an object with a key that is no string", b"{a:1}"),
        ("an object without a colon", b"{\"a\" 1}"),
        ("an object without a comma", b"{\"a\":1 \"b\":2}"),
        ("an object with a trailing comma", b"{\"a\":1,}"),
        ("a value after the value", b"1 2"),
        ("a letter after a number", b"1x"),
        ("an unclosed string", b"\"abc"),
    ];
    for (case, json) in cases {
        let status = json_decode(json).expect_err(case);
        assert_eq!(status.code(), 0, "{case}");
    }
}

#[test]
fn json_decode_takes_spaces_tabs_and_line_breaks_around_a_value() {
    assert_eq!(
        json_decode(b" \t\r\n[] \t\r\n").ok(),
        Some(JsonValue::Array(Vec::new()))
    );
}

#[test]
fn json_decode_refuses_a_value_inside_more_than_100_arrays() {
    let cases: &[(&str, usize, &[u8], bool)] = &[
        ("a number inside 100 arrays", 100, b"1", true),
        ("a number inside 101 arrays", 101, b"1", false),
        ("an empty array inside 100 arrays", 100, b"[]", true),
        ("an empty array inside 101 arrays", 101, b"[]", false),
        ("a number inside 100,000 arrays", 100_000, b"1", false),
    ];
    for (case, depth, value, is_ok) in cases {
        let result = json_decode(&nested(*depth, value));
        assert_eq!(result.is_ok(), *is_ok, "{case}");
    }
}

#[test]
fn a_number_keeps_the_characters_it_is_written_with() {
    let cases: &[(&str, &[u8])] = &[
        ("a number", b"-1.5e+3"),
        ("the characters of a number in any order", b"+.-eE"),
    ];
    for (case, json) in cases {
        assert_eq!(
            json_decode(json).ok(),
            Some(JsonValue::Number(json.to_vec())),
            "{case}"
        );
    }
}

#[test]
fn a_string_keeps_a_zero_and_each_byte_past_ascii() {
    assert_eq!(
        json_decode(b"\"a\\u0000b\xff\"").ok(),
        Some(JsonValue::String(b"a\0b\xff".to_vec()))
    );
}

#[test]
fn two_surrogates_join_into_one_character_in_either_order() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        (
            "a low surrogate, then a high one",
            b"\"\\uDC00\\uD800\"",
            b"\xf0\x90\x80\x80",
        ),
        ("the last pair", b"\"\\uDBFF\\uDFFF\"", b"\xf4\x8f\xbf\xbf"),
        (
            "the last pair reversed",
            b"\"\\uDFFF\\uDBFF\"",
            b"\xf4\x8f\xbf\xbf",
        ),
    ];
    for (case, json, expected) in cases {
        assert_eq!(
            json_decode(json).ok(),
            Some(JsonValue::String(expected.to_vec())),
            "{case}"
        );
    }
}

#[test]
fn an_object_keeps_each_field_in_its_order() {
    let number = |number: &[u8]| JsonValue::Number(number.to_vec());
    assert_eq!(
        object(b"{\"b\":1,\"a\":2,\"b\":3}"),
        JsonObject::new(vec![
            (b"b".to_vec(), number(b"1")),
            (b"a".to_vec(), number(b"2")),
            (b"b".to_vec(), number(b"3")),
        ])
    );
}

#[test]
fn a_getter_reads_the_first_of_two_fields_of_one_name() {
    let mut object = object(b"{\"offset\":1,\"offset\":2}");
    assert_eq!(object.get_required_int_field(b"offset").ok(), Some(1));
    assert_eq!(object.get_required_long_field(b"offset").ok(), Some(1));
    assert_eq!(
        object.get_optional_string_field(b"offset", Vec::new()).ok(),
        Some(b"1".to_vec())
    );
    assert_eq!(
        object.get_required_string_field(b"offset").ok(),
        Some(b"1".to_vec())
    );
    assert_eq!(
        object
            .extract_required_field(b"offset", JsonValueType::Number)
            .ok(),
        Some(JsonValue::Number(b"1".to_vec()))
    );
}

#[test]
fn each_required_getter_refuses_a_missing_field() {
    let mut object = object(b"{\"a\":1}");
    let expected = (400, "Can't find field \"offset\"".to_owned());
    assert_eq!(
        refusal(object.get_required_int_field(b"offset")),
        expected,
        "int"
    );
    assert_eq!(
        refusal(object.get_required_long_field(b"offset")),
        expected,
        "long"
    );
    assert_eq!(
        refusal(object.get_required_string_field(b"offset")),
        expected,
        "string"
    );
    assert_eq!(
        refusal(object.extract_required_field(b"offset", JsonValueType::Object)),
        expected,
        "extract"
    );
}

#[test]
fn extract_required_field_names_the_type_it_takes() {
    let cases: &[(&str, &[u8], JsonValueType, &str)] = &[
        (
            "a null as a number",
            b"null",
            JsonValueType::Number,
            "Number",
        ),
        (
            "a number as a Boolean",
            b"1",
            JsonValueType::Boolean,
            "Boolean",
        ),
        (
            "a Boolean as a string",
            b"true",
            JsonValueType::String,
            "String",
        ),
        (
            "a string as an array",
            b"\"x\"",
            JsonValueType::Array,
            "Array",
        ),
        (
            "an array as an object",
            b"[]",
            JsonValueType::Object,
            "Object",
        ),
        (
            "an object as a number",
            b"{}",
            JsonValueType::Number,
            "Number",
        ),
    ];
    for (case, value, r#type, type_name) in cases {
        let mut object = object(&[b"{\"f\":".as_slice(), value, b"}"].concat());
        assert_eq!(
            refusal(object.extract_required_field(b"f", *r#type)),
            (400, format!("Field \"f\" must be of type {type_name}")),
            "{case}"
        );
    }
}

#[test]
fn the_integer_getters_refuse_a_value_of_another_type() {
    for (case, value) in [
        ("a Boolean", b"true".as_slice()),
        ("a null", b"null"),
        ("an array", b"[]"),
        ("an object", b"{}"),
    ] {
        let object = object(&[b"{\"offset\":".as_slice(), value, b"}"].concat());
        let expected = (400, "Field \"offset\" must be a Number".to_owned());
        assert_eq!(
            refusal(object.get_required_int_field(b"offset")),
            expected,
            "{case} as an int"
        );
        assert_eq!(
            refusal(object.get_required_long_field(b"offset")),
            expected,
            "{case} as a long"
        );
    }
}

#[test]
fn get_required_int_field_takes_each_int32_as_a_number_or_a_string() {
    let cases: &[(&str, &[u8], i32)] = &[
        ("the greatest", b"2147483647", 2_147_483_647),
        ("the least", b"-2147483648", -2_147_483_648),
        ("the greatest as a string", b"\"2147483647\"", 2_147_483_647),
    ];
    for (case, value, expected) in cases {
        let object = object(&[b"{\"offset\":".as_slice(), value, b"}"].concat());
        assert_eq!(
            object.get_required_int_field(b"offset").ok(),
            Some(*expected),
            "{case}"
        );
    }
}

#[test]
fn get_required_int_field_refuses_each_other_number() {
    let cases: &[(&str, &[u8])] = &[
        ("a plus sign", b"\"+1\""),
        ("a leading zero", b"\"01\""),
        ("a negative zero", b"\"-0\""),
        ("a fraction", b"1.0"),
        ("an exponent", b"1e3"),
        ("one past the greatest", b"2147483648"),
        ("one before the least", b"-2147483649"),
        ("an empty string", b"\"\""),
        ("a leading space", b"\" 1\""),
        ("letters", b"\"abc\""),
    ];
    for (case, value) in cases {
        let object = object(&[b"{\"offset\":".as_slice(), value, b"}"].concat());
        assert_eq!(
            refusal(object.get_required_int_field(b"offset")),
            (400, "Field \"offset\" must be a valid Number".to_owned()),
            "{case}"
        );
    }
}

#[test]
fn get_required_long_field_takes_each_int64_and_refuses_each_other_number() {
    let cases: &[(&str, &[u8], Option<i64>)] = &[
        (
            "the greatest",
            b"9223372036854775807",
            Some(9_223_372_036_854_775_807),
        ),
        (
            "the least",
            b"-9223372036854775808",
            Some(-9_223_372_036_854_775_808),
        ),
        ("one past the greatest", b"9223372036854775808", None),
        ("one before the least", b"-9223372036854775809", None),
    ];
    for (case, value, expected) in cases {
        let object = object(&[b"{\"id\":".as_slice(), value, b"}"].concat());
        let result = object.get_required_long_field(b"id");
        match expected {
            Some(expected) => assert_eq!(result.ok(), Some(*expected), "{case}"),
            None => assert_eq!(
                refusal(result),
                (400, "Field \"id\" must be a valid Number".to_owned()),
                "{case}"
            ),
        }
    }
}

#[test]
fn the_string_getters_refuse_a_value_of_another_type() {
    for (case, value) in [
        ("a Boolean", b"true".as_slice()),
        ("a null", b"null"),
        ("an array", b"[]"),
        ("an object", b"{}"),
    ] {
        let object = object(&[b"{\"type\":".as_slice(), value, b"}"].concat());
        let expected = (400, "Field \"type\" must be of type String".to_owned());
        assert_eq!(
            refusal(object.get_optional_string_field(b"type", Vec::new())),
            expected,
            "{case} as an optional string"
        );
        assert_eq!(
            refusal(object.get_required_string_field(b"type")),
            expected,
            "{case} as a required string"
        );
    }
}
