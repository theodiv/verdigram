use std::fs;
use std::path::Path;

use super::*;

const CHECKOUT: &str = "tests/data/telegram_bot_api";

/// Returns a file of the pinned TDLib, or `None` where the clone holds no
/// checkout to read it from.
fn pinned_source(path: &str) -> Option<String> {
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

/// Returns the bytes that the `case` labels of a stretch of C++ name.
fn case_labels(code: &str) -> Vec<u8> {
    code.split("case ")
        .skip(1)
        .map(|label| {
            let label = label.split(':').next().unwrap_or_default().trim();
            match label {
                "'\\n'" => b'\n',
                "'\\r'" => b'\r',
                _ => label
                    .parse()
                    .unwrap_or_else(|_| panic!("a case label that is no byte: {label}")),
            }
        })
        .collect()
}

#[test]
fn space_characters_match_the_pinned_source() {
    let Some(source) = pinned_source("td/telegram/misc.cpp") else {
        return;
    };
    let start = source
        .find("space_characters[] = {")
        .expect("strip_empty_characters() declares space_characters");
    let initializer = &source[start..];
    let initializer = &initializer[..initializer.find("};").expect("the initializer closes")];

    let pinned: Vec<String> = initializer
        .split("u8\"")
        .skip(1)
        .map(|literal| {
            let escape = literal.split('"').next().unwrap_or_default();
            let code = escape
                .strip_prefix("\\u")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(char::from_u32)
                .unwrap_or_else(|| panic!("a literal that is no \\u escape: {escape}"));
            code.to_string()
        })
        .collect();
    assert_eq!(pinned, SPACE_CHARACTERS);
}

#[test]
fn space_characters_each_take_three_bytes() {
    for space_ch in SPACE_CHARACTERS {
        assert_eq!(space_ch.len(), 3, "{space_ch:?}");
    }
}

#[test]
fn clean_input_string_treats_each_ascii_byte_as_its_pinned_switch_does() {
    let Some(source) = pinned_source("td/telegram/misc.cpp") else {
        return;
    };
    let function = &source[source
        .find("bool clean_input_string(")
        .expect("misc.cpp defines clean_input_string()")..];
    let switch = &function[function
        .find("switch (c) {")
        .expect("clean_input_string() switches on each byte")..];
    let cases = &switch[..switch.find("default:").expect("the switch has a default")];

    // Each group of labels ends at its break: the first group's bytes become
    // spaces, and the second's are removed.
    let groups: Vec<Vec<u8>> = cases.split("break;").map(case_labels).collect();
    let (spaced, removed) = (&groups[0], &groups[1]);
    assert!(!spaced.is_empty() && !removed.is_empty(), "{groups:?}");
    for c in 0..=0x7F_u8 {
        let expected: &[u8] = if spaced.contains(&c) {
            b" "
        } else if removed.contains(&c) {
            b""
        } else {
            &[c]
        };
        let mut str = vec![c];
        assert!(clean_input_string(&mut str), "{c:#04x}");
        assert_eq!(str, expected, "{c:#04x}");
    }
}

#[test]
fn replace_offending_characters_keeps_the_last_mark_of_a_run_that_ends_the_string() {
    let mut str = "\u{200F}\u{200E}".as_bytes().to_vec();
    replace_offending_characters(&mut str);
    assert_eq!(str, "\u{200C}\u{200E}".as_bytes());
}

#[test]
fn clean_input_string_keeps_each_character_its_limit_reaches_whole() {
    let cases: &[(&str, Vec<u8>, Vec<u8>)] = &[
        (
            "a character of two bytes before the limit",
            [&[b'a'; 34995][..], "\u{e9}b".as_bytes()].concat(),
            [&[b'a'; 34995][..], "\u{e9}".as_bytes()].concat(),
        ),
        (
            "a character of three bytes before the limit",
            [&[b'a'; 34995][..], "\u{20ac}b".as_bytes()].concat(),
            [&[b'a'; 34995][..], "\u{20ac}".as_bytes()].concat(),
        ),
        (
            "a character that starts at the limit",
            [&[b'a'; 34996][..], "\u{e9}b".as_bytes()].concat(),
            vec![b'a'; 34996],
        ),
    ];
    for (case, str, expected) in cases {
        let mut cleaned = str.clone();
        assert!(clean_input_string(&mut cleaned), "{case}");
        assert_eq!(cleaned.len(), expected.len(), "{case}");
        assert!(cleaned == *expected, "{case}");
    }
}

#[test]
fn strip_empty_characters_returns_text_that_is_not_utf8_as_upstream_does() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        ("a lead byte alone", b"\xE2", b"\xE2"),
        (
            "a lead byte and a continuation byte",
            b" \xE2\x80",
            b"\xE2\x80",
        ),
        ("an empty character's first byte", b"\xC2", b"\xC2"),
        (
            "a byte order mark's first two bytes",
            b"\xEF\xBB",
            b"\xEF\xBB",
        ),
        (
            "a tag character's first three bytes",
            b"\xF3\xA0\x80",
            b"\xF3\xA0\x80",
        ),
        // Upstream reads the stale A0 past the cleaned string, so its check
        // passes where this one fails; both return the text.
        (
            "a lead byte before stale bytes",
            b"\xE2\x80\x80\xC2\xA0\xC2",
            b"\xC2\xA0\xC2",
        ),
    ];
    for (case, str, expected) in cases {
        assert_eq!(
            strip_empty_characters(str.to_vec(), str.len(), false),
            *expected,
            "{case}"
        );
    }
}

#[test]
fn is_empty_string_holds_for_empty_characters_alone() {
    let cases: &[(&str, &str, bool)] = &[
        ("an empty string", "", true),
        ("spaces and line feeds", " \n \n", true),
        ("the spaces trim drops", "\t\r\0\u{b}", true),
        ("a space character", "\u{3000}", true),
        (
            "each empty character",
            "\u{200B}\u{200C}\u{200D}\u{200E}\u{200F}",
            true,
        ),
        ("a right-to-left override", "\u{202E}", true),
        ("a byte order mark", "\u{FEFF}", true),
        ("a no-break space", "\u{a0}", true),
        ("a letter", "a", false),
        ("a word joiner", "\u{2060}", false),
        ("a letter after empty characters", "\u{200B}\u{a0} a", false),
    ];
    for (case, str, expected) in cases {
        assert_eq!(is_empty_string(str.as_bytes()), *expected, "{case}");
    }
}
