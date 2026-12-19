// Ported from test/string_cleaning.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::cleaning::{clean_input_string, strip_empty_characters};

// Ported from test/string_cleaning.cpp, check_clean_input_string().
fn check_clean_input_string(str: &[u8], expected: &[u8], expected_result: bool) {
    let mut cleaned = str.to_vec();
    let result = clean_input_string(&mut cleaned);
    assert_eq!(expected_result, result, "{str:02x?}");
    if result {
        assert_eq!(expected, cleaned, "{str:02x?}");
    }
}

// Ported from test/string_cleaning.cpp,
// TEST(StringCleaning, clean_input_string).
#[test]
fn string_cleaning_clean_input_string() {
    check_clean_input_string(b"/abc", b"/abc", true);
    check_clean_input_string(&[b'a'; 50000], &[b'a'; 34996], true);
    check_clean_input_string(b"\xff", b"", false);
    check_clean_input_string(b"\xc0\x80", b"", false);
    check_clean_input_string(b"\xd0", b"", false);
    check_clean_input_string(b"\xe0\xaf", b"", false);
    check_clean_input_string(b"\xf0\xa6", b"", false);
    check_clean_input_string(b"\xf0\xa6\x88", b"", false);
    check_clean_input_string(b"\xf4\x8f\xbf\xbf", b"\xf4\x8f\xbf\xbf", true);
    check_clean_input_string(b"\xf4\x8f\xbf\xc0", b"", false);
    check_clean_input_string(b"\r\r\r\r\r\r\r", b"", true);
    check_clean_input_string(b"\r\n\r\n\r\n\r\n\r\n\r\n\r", b"\n\n\n\n\n\n", true);
    check_clean_input_string(
        b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\x10\x11\x12\x13\
          \x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\x20\x21",
        b"          \x0a                     \x21",
        true,
    );
    check_clean_input_string(
        b"\xe2\x80\xa7\xe2\x80\xa8\xe2\x80\xa9\xe2\x80\xaa\xe2\x80\xab\xe2\x80\xac\xe2\x80\xad\
          \xe2\x80\xae\xe2\x80\xaf",
        b"\xe2\x80\xa7\xe2\x80\xaf",
        true,
    );
    check_clean_input_string(
        b"\xe2\x80\x8f\xe2\x80\x8f  \xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8c \
          \xe2\x80\x8f\xe2\x80\x8e \xe2\x80\x8f",
        b"\xe2\x80\x8c\xe2\x80\x8f  \xe2\x80\x8c\xe2\x80\x8c\xe2\x80\x8e\xe2\x80\x8c \
          \xe2\x80\x8c\xe2\x80\x8e \xe2\x80\x8f",
        true,
    );
    check_clean_input_string(b"\xcc\xb3\xcc\xbf\xcc\x8a", b"", true);
}

// Ported from test/string_cleaning.cpp, check_strip_empty_characters().
fn check_strip_empty_characters(str: &[u8], max_length: usize, expected: &[u8], strip_rtlo: bool) {
    assert_eq!(
        expected,
        strip_empty_characters(str.to_vec(), max_length, strip_rtlo),
        "{str:02x?}"
    );
}

// Ported from test/string_cleaning.cpp,
// TEST(StringCleaning, strip_empty_characters).
#[test]
fn string_cleaning_strip_empty_characters() {
    check_strip_empty_characters(b"/abc", 4, b"/abc", false);
    check_strip_empty_characters(b"/abc", 3, b"/ab", false);
    check_strip_empty_characters(b"/abc", 0, b"", false);
    check_strip_empty_characters(b"/abc", 10000000, b"/abc", false);
    let spaces = "\u{1680}\u{180E}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\
                  \u{2008}\u{2009}\u{200A}\u{202F}\u{205F}\u{2800}\u{3000}\u{FFFC}\u{FFFC}"
        .as_bytes();
    let spaces_replace = b"                   ";
    let rtlo = "\u{202E}".as_bytes();
    let empty: &[u8] = b"\xE2\x80\x8B\xE2\x80\x8C\xE2\x80\x8D\xE2\x80\x8E\xE2\x80\x8F\xE2\x80\xAE\
                        \xC2\xA0\xC2\xA0";

    check_strip_empty_characters(spaces, 1000000, b"", false);
    check_strip_empty_characters(&[spaces, rtlo].concat(), 1000000, b"", false);
    check_strip_empty_characters(&[spaces, rtlo].concat(), 1000000, b"", true);
    check_strip_empty_characters(
        &[spaces, rtlo, b"a"].concat(),
        1000000,
        &[rtlo, b"a"].concat(),
        false,
    );
    check_strip_empty_characters(&[spaces, rtlo, b"a"].concat(), 1000000, b"a", true);
    check_strip_empty_characters(empty, 1000000, b"", false);
    check_strip_empty_characters(
        &[empty, b"a"].concat(),
        1000000,
        &[empty, b"a"].concat(),
        false,
    );
    check_strip_empty_characters(
        &[spaces, empty, spaces, b"abc", spaces].concat(),
        1000000,
        &[empty, spaces_replace, b"abc"].concat(),
        false,
    );
    check_strip_empty_characters(
        &[spaces, spaces, empty, spaces, spaces, empty, empty].concat(),
        1000000,
        b"",
        false,
    );
    check_strip_empty_characters(b"\r\r\r\r\r\r\r", 1000000, b"", false);
    check_strip_empty_characters(b"\r\n\r\n\r\n\r\n\r\n\r\n\r", 1000000, b"", false);
    check_strip_empty_characters(b" \t\r\n\0\x0ba\x0b\0\n\r\t ", 1000000, b"a", false);
    check_strip_empty_characters(
        b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\x10\x11\x12\
          \x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\x20\x21",
        1000000,
        b"\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\x10\x11\x12\x13\x14\
          \x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f\x20\x21",
        false,
    );
    check_strip_empty_characters(b"\xcc\xb3\xcc\xbf\xcc\x8a", 2, b"\xcc\xb3\xcc\xbf", false);
    check_strip_empty_characters(
        b"\xe2\x80\xa7\xe2\x80\xa8\xe2\x80\xa9\xe2\x80\xaa\xe2\x80\xab\xe2\x80\xac\xe2\x80\xad\
          \xe2\x80\xae",
        3,
        b"\xe2\x80\xa7\xe2\x80\xa8\xe2\x80\xa9",
        false,
    );
    check_strip_empty_characters(
        b"\xF3\x9F\xBF\xBF\xF3\xA0\x80\x80\xF3\xA0\x80\x81\xF3\xA0\x80\xBF\xF3\xA0\x81\x80\
          \xF3\xA0\x81\x81\xF3\xA0\x81\xBF\xF3\xA0\x82\x80",
        9,
        b"\xF3\x9F\xBF\xBF      \xF3\xA0\x82\x80",
        false,
    );
}
