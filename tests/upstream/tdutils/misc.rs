// Ported from tdutils/test/misc.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdutils::algorithm::remove_if;
use crate::tdutils::strings::{full_split, split, to_integer, to_integer_safe};
use crate::tdutils::utf8::check_utf8;

// Ported from tdutils/test/misc.cpp, test_remove_if().
fn test_remove_if(v: &[i32], func: impl Fn(&i32) -> bool, expected: &[i32]) {
    let mut removed = v.to_vec();
    remove_if(&mut removed, func);
    assert_eq!(expected, removed, "{v:?}");
}

// Ported from tdutils/test/misc.cpp, TEST(Misc, remove_if).
#[test]
fn misc_remove_if() {
    let odd = |x: &i32| x % 2 == 1;
    let even = |x: &i32| x % 2 == 0;
    let all = |_: &i32| true;
    let none = |_: &i32| false;

    let mut v = vec![1, 2, 3, 4, 5, 6];
    test_remove_if(&v, odd, &[2, 4, 6]);
    test_remove_if(&v, even, &[1, 3, 5]);
    test_remove_if(&v, all, &[]);
    test_remove_if(&v, none, &v);

    v = vec![1, 3, 5, 2, 4, 6];
    test_remove_if(&v, odd, &[2, 4, 6]);
    test_remove_if(&v, even, &[1, 3, 5]);
    test_remove_if(&v, all, &[]);
    test_remove_if(&v, none, &v);

    v.clear();
    test_remove_if(&v, odd, &v);
    test_remove_if(&v, even, &v);
    test_remove_if(&v, all, &v);
    test_remove_if(&v, none, &v);

    v.push(-1);
    test_remove_if(&v, odd, &v);
    test_remove_if(&v, even, &v);
    test_remove_if(&v, all, &[]);
    test_remove_if(&v, none, &v);

    v[0] = 1;
    test_remove_if(&v, odd, &[]);
    test_remove_if(&v, even, &v);
    test_remove_if(&v, all, &[]);
    test_remove_if(&v, none, &v);

    v[0] = 2;
    test_remove_if(&v, odd, &v);
    test_remove_if(&v, even, &[]);
    test_remove_if(&v, all, &[]);
    test_remove_if(&v, none, &v);
}

// Ported from tdutils/test/misc.cpp, TEST(Misc, to_integer), without its
// checks of unsigned and 16-bit types.
#[test]
fn misc_to_integer() {
    assert_eq!(to_integer::<i32>(b"-1234567"), -1234567);
    assert_eq!(to_integer::<i64>(b"-1234567"), -1234567);
    assert_eq!(to_integer::<i64>(b"-12345678910111213"), -12345678910111213);

    assert_eq!(to_integer_safe::<i32>(b"-1234567").ok(), Some(-1234567));
    assert_eq!(to_integer_safe::<i64>(b"-1234567").ok(), Some(-1234567));
    assert_eq!(
        to_integer_safe::<i64>(b"-12345678910111213").ok(),
        Some(-12345678910111213)
    );
}

// Ported from tdutils/test/misc.cpp, test_check_utf8().
fn test_check_utf8(str: &[u8], result: bool) {
    assert_eq!(result, check_utf8(str), "{str:02x?}");
}

// Ported from tdutils/test/misc.cpp, TEST(Misc, check_utf8).
#[test]
fn misc_check_utf8() {
    test_check_utf8(b"", true);
    test_check_utf8(b"\xe0", false);
    test_check_utf8(b"\xf0", false);
    test_check_utf8(b"\xff", false);
    for i in 0..=255_u8 {
        test_check_utf8(&[i; 1], i <= 0x7F);
        test_check_utf8(&[i; 2], i <= 0x7F);
        test_check_utf8(&[i; 10], i <= 0x7F);
    }
    test_check_utf8(b"artem", true);
    test_check_utf8("артем".as_bytes(), true);
    test_check_utf8(b"\xAF", false);
    test_check_utf8(b"\xAF\xAF", false);
    test_check_utf8(b"\xB0\x00", false);
    test_check_utf8(b"\xB0\x80", false);
    test_check_utf8(b"\xB1\x7F", false);
    test_check_utf8(b"\xB1\x80", false);
    test_check_utf8(b"\xB1\x8F", false);
    test_check_utf8(b"\xC2\x80", true);
    test_check_utf8(b"\xC2\x8F", true);
    test_check_utf8(b"\xCF\xAF", true);
    test_check_utf8(b"\xDF\xBF", true);
    test_check_utf8(b"\xDF\xC0", false);
    test_check_utf8(b"\xE0\xBF", false);
    test_check_utf8(b"\xE0\x90\x80", false);
    test_check_utf8(b"\xE0\x9F\x80", false);
    test_check_utf8(b"\xE0\xA0\x80", true);
    test_check_utf8(b"\xED\x9F\xBF", true);
    test_check_utf8(b"\xED\x9F\xC0", false);
    test_check_utf8(b"\xED\xA0\x80", false);
    test_check_utf8(b"\xED\xA0\xBF", false);
    test_check_utf8(b"\xED\xBF\xBF", false);
    test_check_utf8(b"\xEE\x80\x80", true);
    test_check_utf8(b"\xEF\xBF\xBF", true);
    test_check_utf8(b"\xEF\xBF\xC0", false);
    test_check_utf8(b"\xEF\xC0\xBF", false);
    test_check_utf8(b"\xF0\xBF\xBF", false);
    test_check_utf8(b"\xEF\x90\x80\x80", false);
    test_check_utf8(b"\xF0\x8F\x80\x80", false);
    test_check_utf8(b"\xF0\x90\x80\x80", true);
    test_check_utf8(b"\xF4\x8F\xBF\xBF", true);
    test_check_utf8(b"\xF5\x8F\xBF\xBF", false);
    test_check_utf8(b"\xF4\x90\x80\x80", false);
    test_check_utf8(b"\xF4\x90\xBF\xBF", false);
    test_check_utf8(b"\xF4\x8F\xC0\x80", false);
    test_check_utf8(b"\xF4\x8F\xC0\xBF", false);
    test_check_utf8(b"\xF4\x8F\xBF\xC0", false);
}

// Ported from tdutils/test/misc.cpp, test_split().
fn test_split(str: &[u8], expected: (&[u8], &[u8])) {
    assert_eq!(expected, split(str, b' '), "{}", str.escape_ascii());
}

// Ported from tdutils/test/misc.cpp, TEST(Misc, split).
#[test]
fn misc_split() {
    test_split(b"", (b"", b""));
    test_split(b" ", (b"", b""));
    test_split(b"abcdef", (b"abcdef", b""));
    test_split(b"abc def", (b"abc", b"def"));
    test_split(b"a bcdef", (b"a", b"bcdef"));
    test_split(b" abcdef", (b"", b"abcdef"));
    test_split(b"abcdef ", (b"abcdef", b""));
    test_split(b"ab cd ef", (b"ab", b"cd ef"));
    test_split(b"ab cdef ", (b"ab", b"cdef "));
    test_split(b" abcd ef", (b"", b"abcd ef"));
    test_split(b" abcdef ", (b"", b"abcdef "));
}

// Ported from tdutils/test/misc.cpp,
// test_full_split(td::Slice str, const td::vector<td::Slice> &expected).
fn test_full_split(str: &[u8], expected: &[&[u8]]) {
    let parts = full_split(str, b' ', usize::MAX);
    assert_eq!(expected, parts, "{}", str.escape_ascii());
}

// Ported from tdutils/test/misc.cpp, test_full_split(td::Slice str, char c).
fn test_full_split_by(str: &[u8], c: u8, max_parts: usize, expected: &[&[u8]]) {
    let parts = full_split(str, c, max_parts);
    assert_eq!(expected, parts, "{}", str.escape_ascii());
}

// Ported from tdutils/test/misc.cpp, TEST(Misc, full_split).
#[test]
fn misc_full_split() {
    test_full_split(b"", &[]);
    test_full_split(b" ", &[b"", b""]);
    test_full_split(b"  ", &[b"", b"", b""]);
    test_full_split(b"abcdef", &[b"abcdef"]);
    test_full_split(b"abc def", &[b"abc", b"def"]);
    test_full_split(b"a bcdef", &[b"a", b"bcdef"]);
    test_full_split(b" abcdef", &[b"", b"abcdef"]);
    test_full_split(b"abcdef ", &[b"abcdef", b""]);
    test_full_split(b"ab cd ef", &[b"ab", b"cd", b"ef"]);
    test_full_split(b"ab cdef ", &[b"ab", b"cdef", b""]);
    test_full_split(b" abcd ef", &[b"", b"abcd", b"ef"]);
    test_full_split(b" abcdef ", &[b"", b"abcdef", b""]);
    test_full_split(b" ab cd ef ", &[b"", b"ab", b"cd", b"ef", b""]);
    test_full_split(
        b"  ab  cd  ef  ",
        &[b"", b"", b"ab", b"", b"cd", b"", b"ef", b"", b""],
    );
    test_full_split_by(b"ab cd ef gh", b' ', 3, &[b"ab", b"cd", b"ef gh"]);
}
