use super::*;

fn characters() -> impl Iterator<Item = (char, Vec<u8>)> {
    (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .map(|character| (character, character.to_string().into_bytes()))
}

#[test]
fn a_continuation_byte_is_no_first_code_unit() {
    for c in 0..=u8::MAX {
        let continuation = (0x80..=0xBF).contains(&c);
        assert_eq!(
            is_utf8_character_first_code_unit(c),
            !continuation,
            "{c:#04x}"
        );
    }
}

#[test]
fn utf8_length_counts_each_character_once() {
    for (character, encoded) in characters() {
        assert_eq!(utf8_length(&encoded), 1, "{character:?}");
    }
}

#[test]
fn utf8_length_counts_every_byte_but_continuation_bytes() {
    assert_eq!(utf8_length(b"\x80\xBFa\xC0\xFF"), 3);
}

#[test]
fn utf8_truncate_keeps_the_text_up_to_its_first_length_characters() {
    let cases: &[(&str, &[u8], usize, &[u8])] = &[
        ("a text of the length", b"abc", 3, b"abc"),
        ("a text under the length", b"abc", 5, b"abc"),
        ("a cut inside the text", b"abcd", 2, b"ab"),
        ("a length of zero", b"abc", 0, b""),
        (
            "characters of two, three, and four bytes",
            "\u{e9}\u{20ac}\u{1f600}b".as_bytes(),
            3,
            "\u{e9}\u{20ac}\u{1f600}".as_bytes(),
        ),
        (
            "more bytes than the length, but no more characters",
            "\u{e9}\u{e9}".as_bytes(),
            2,
            "\u{e9}\u{e9}".as_bytes(),
        ),
        (
            "continuation bytes before the first character",
            b"\x80\x80ab",
            0,
            b"\x80\x80",
        ),
    ];
    for (case, text, length, expected) in cases {
        assert_eq!(utf8_truncate(text, *length), *expected, "{case}");
    }
}

#[test]
fn check_utf8_accepts_every_character() {
    for (character, encoded) in characters() {
        assert!(check_utf8(&encoded), "{character:?}");
    }
}

#[test]
fn check_utf8_agrees_with_the_standard_library_up_to_two_bytes() {
    assert!(check_utf8(b""));
    for first in 0..=u8::MAX {
        let one = [first];
        assert_eq!(
            check_utf8(&one),
            std::str::from_utf8(&one).is_ok(),
            "{one:02x?}"
        );
        for second in 0..=u8::MAX {
            let two = [first, second];
            assert_eq!(
                check_utf8(&two),
                std::str::from_utf8(&two).is_ok(),
                "{two:02x?}"
            );
        }
    }
}

#[test]
fn utf8_utf16_length_counts_each_characters_utf16_code_units() {
    for (character, encoded) in characters() {
        assert_eq!(
            utf8_utf16_length(&encoded),
            character.len_utf16(),
            "{character:?}"
        );
    }
}

#[test]
fn utf8_utf16_length_counts_two_for_each_lead_byte_from_f0_to_f7() {
    let cases: &[(&str, &[u8], usize)] = &[
        ("a valid lead byte", b"\xF0", 2),
        ("a lead byte past U+10FFFF", b"\xF5", 2),
        ("the last of them", b"\xF7", 2),
        ("a byte after them", b"\xF8", 1),
    ];
    for (case, text, expected) in cases {
        assert_eq!(utf8_utf16_length(text), *expected, "{case}");
    }
}

#[test]
fn utf8_utf16_truncate_keeps_the_text_up_to_its_first_length_code_units() {
    let cases: &[(&str, &[u8], usize, &[u8])] = &[
        ("a text of the length", b"abc", 3, b"abc"),
        ("a text under the length", b"abc", 5, b"abc"),
        ("a cut inside the text", b"abcd", 2, b"ab"),
        ("a length of zero", b"abc", 0, b""),
        (
            "a surrogate pair counted as two",
            "\u{1f600}ab".as_bytes(),
            3,
            "\u{1f600}a".as_bytes(),
        ),
        (
            "a length that ends inside a surrogate pair",
            "a\u{1f600}bc".as_bytes(),
            2,
            "a\u{1f600}bc".as_bytes(),
        ),
        (
            "continuation bytes before the first character",
            b"\x80\x80ab",
            0,
            b"\x80\x80",
        ),
    ];
    for (case, text, length, expected) in cases {
        assert_eq!(utf8_utf16_truncate(text, *length), *expected, "{case}");
    }
}

#[test]
fn utf8_utf16_substr_takes_length_code_units_from_offset() {
    // Each case holds its name, its text, the offset, the length, and the
    // substring.
    type Case = (&'static str, &'static [u8], usize, usize, &'static [u8]);

    let cases: &[Case] = &[
        ("the whole text", b"abc", 0, 3, b"abc"),
        ("a middle", b"abcd", 1, 2, b"bc"),
        ("an offset past the end", b"abc", 5, 1, b""),
        (
            "an offset after a surrogate pair",
            "\u{1f600}ab".as_bytes(),
            2,
            1,
            b"a",
        ),
        (
            "an offset inside a surrogate pair",
            "a\u{1f600}bc".as_bytes(),
            2,
            1,
            b"",
        ),
    ];
    for (case, text, offset, length, expected) in cases {
        assert_eq!(
            utf8_utf16_substr(text, *offset, *length),
            *expected,
            "{case}"
        );
    }
}
