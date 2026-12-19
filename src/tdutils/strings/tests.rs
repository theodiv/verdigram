use super::*;

/// The bytes that `is_space` holds for.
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
