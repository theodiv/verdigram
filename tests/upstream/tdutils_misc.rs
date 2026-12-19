// Ported from tdutils/test/misc.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

//! The tests of tdutils' general utilities, as far as the crate ports them.

use crate::tdutils::utf8::check_utf8;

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
