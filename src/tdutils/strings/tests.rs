use super::*;

const SPACES: [u8; 6] = *b" \t\r\n\0\x0b";

#[test]
fn to_lower_lowercases_ascii_letters_alone() {
    for c in 0..=u8::MAX {
        assert_eq!(to_lower(c), c.to_ascii_lowercase(), "{c:#04x}");
    }
}

#[test]
fn to_lower_inplace_lowercases_the_slice_it_returns() {
    let mut text = *b"MiXeD \xC3\x89";

    let returned = to_lower_inplace(&mut text).to_vec();

    assert_eq!(returned, b"mixed \xC3\x89");
    assert_eq!(&text, b"mixed \xC3\x89");
}

#[test]
fn is_space_holds_for_six_ascii_bytes_alone() {
    for c in 0..=u8::MAX {
        assert_eq!(is_space(c), SPACES.contains(&c), "{c:#04x}");
    }
}

#[test]
fn trim_drops_the_spaces_at_both_ends() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        ("an empty text", b"", b""),
        ("spaces alone", &SPACES, b""),
        ("a text with nothing to trim", b"a b", b"a b"),
        (
            "each space at each end",
            b" \t\r\n\0\x0ba b \t\r\n\0\x0b",
            b"a b",
        ),
        ("a form feed, which is no space", b"\x0ca\x0c", b"\x0ca\x0c"),
        (
            "a no-break space, which is no space",
            "\u{a0}a".as_bytes(),
            "\u{a0}a".as_bytes(),
        ),
    ];
    for (case, text, expected) in cases {
        assert_eq!(trim(text), *expected, "{case}");
    }
}

#[test]
fn character_classes_hold_for_ascii_bytes_alone() {
    for c in 0..=u8::MAX {
        assert_eq!(is_alpha(c), c.is_ascii_alphabetic(), "{c:#04x}");
        assert_eq!(is_digit(c), c.is_ascii_digit(), "{c:#04x}");
        assert_eq!(is_alnum(c), c.is_ascii_alphanumeric(), "{c:#04x}");
        assert_eq!(is_hex_digit(c), c.is_ascii_hexdigit(), "{c:#04x}");
    }
}

#[test]
fn to_integer_wraps_within_the_types_width() {
    let cases: &[(&str, &[u8], i32)] = &[
        ("the greatest value", b"2147483647", i32::MAX),
        ("one past it", b"2147483648", i32::MIN),
        ("the least value", b"-2147483648", i32::MIN),
        ("one below it", b"-2147483649", i32::MAX),
        ("the greatest unsigned value", b"4294967295", -1),
        ("a value that wraps", b"4294967297", 1),
        ("eleven digits", b"99999999999", 1_215_752_191),
        ("digits before other bytes", b"12abc", 12),
        ("an empty string", b"", 0),
        ("a minus sign alone", b"-", 0),
        ("a plus sign", b"+5", 0),
    ];
    for (case, str, expected) in cases {
        assert_eq!(to_integer::<i32>(str), *expected, "{case}");
    }

    let cases: &[(&str, &[u8], i64)] = &[
        ("the greatest value", b"9223372036854775807", i64::MAX),
        ("one past it", b"9223372036854775808", i64::MIN),
        ("the least value", b"-9223372036854775808", i64::MIN),
        ("the greatest unsigned value", b"18446744073709551615", -1),
        ("a value that wraps", b"18446744073709551617", 1),
    ];
    for (case, str, expected) in cases {
        assert_eq!(to_integer::<i64>(str), *expected, "{case}");
    }
}

#[test]
fn to_integer_safe_refuses_what_its_value_does_not_spell() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        (
            "leading zeros",
            b"007",
            b"Can't parse as an integer string \"007\"",
        ),
        (
            "a negative zero",
            b"-0",
            b"Can't parse as an integer string \"-0\"",
        ),
        (
            "an empty string",
            b"",
            b"Can't parse as an integer string \"\"",
        ),
        (
            "a value past the type",
            b"2147483648",
            b"Can't parse as an integer string \"2147483648\"",
        ),
        (
            "invalid UTF-8",
            b"1\xff",
            b"Strings must be encoded in UTF-8",
        ),
    ];
    for (case, str, message) in cases {
        let status = to_integer_safe::<i32>(str).expect_err(case);
        assert_eq!((status.code(), status.message()), (0, *message), "{case}");
    }
}
