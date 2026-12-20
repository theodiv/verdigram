// Ported from test/link.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::link_manager;

// Ported from test/link.cpp, check_link(), without its check of what the
// matchers find_tg_urls() and find_urls() find in the link, which the port of
// find_entities() leaves out.
fn check_link(url: &[u8], expected: &[u8]) {
    let result = link_manager::check_link(url, false, false);
    match result {
        Ok(result) => assert_eq!(expected, result, "{}", url.escape_ascii()),
        Err(_) => assert!(expected.is_empty(), "{}", url.escape_ascii()),
    }
}

// Ported from test/link.cpp, TEST(Link, check_link).
#[test]
fn link_check_link() {
    check_link(b"sftp://google.com", b"");
    check_link(b"tg://google_com", b"tg://google_com/");
    check_link(b"tOn://google", b"ton://google/");
    check_link(b"httP://google.com?1#tes", b"http://google.com/?1#tes");
    check_link(b"httPs://google.com/?1#tes", b"https://google.com/?1#tes");
    check_link(b"http://google.com:0", b"");
    check_link(b"http://google.com:0000000001", b"http://google.com:1/");
    check_link(b"http://google.com:-1", b"");
    check_link(b"tg://google?1#tes", b"tg://google?1#tes");
    check_link(b"tg://google/?1#tes", b"tg://google?1#tes");
    check_link(b"TG:_", b"tg://_/");
    check_link(b"sftp://google.com", b"");
    check_link(b"sftp://google.com", b"");
    check_link(b"http:google.com", b"");
    check_link(b"tg://http://google.com", b"");
    check_link(b"tg:http://google.com", b"");
    check_link(b"tg:https://google.com", b"");
    check_link(b"tg:test@google.com", b"");
    check_link(b"tg:google.com:80", b"");
    check_link(b"tg:google-com", b"tg://google-com/");
    check_link(b"tg:google.com", b"");
    check_link(b"tg:google.com:0", b"");
    check_link(b"tg:google.com:a", b"");
    check_link(b"tg:[2001:db8:0:0:0:ff00:42:8329]", b"");
    check_link(b"tg:127.0.0.1", b"");
    check_link(
        b"http://[2001:db8:0:0:0:ff00:42:8329]",
        b"http://[2001:db8:0:0:0:ff00:42:8329]/",
    );
    check_link(b"http://localhost", b"");
    check_link(b"http://..", b"http://../");
    check_link(b"..", b"http://../");
    check_link(b"https://.", b"");
    check_link(b"tOnSiTe://google", b"tonsite://google/");
    check_link(
        b"tOnSiTe://google.ton?t=1#we",
        b"tonsite://google.ton?t=1#we",
    );
}
