// Ported from tdutils/test/HttpUrl.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdutils::http_url::{Protocol, parse_url};
use crate::tdutils::strings::{is_alnum, to_lower};

// Ported from tdutils/test/HttpUrl.cpp,
// test_parse_url(const td::string &url, td::string userinfo).
fn test_parse_url(
    url: &[u8],
    userinfo: &[u8],
    host: &[u8],
    is_ipv6: bool,
    specified_port: i32,
    port: i32,
) {
    for query in [b"".as_slice(), b"/.com", b"#", b"?t=1"] {
        let url = [url, query].concat();
        let context = url.escape_ascii().to_string();
        let http_url = parse_url(&url, Protocol::Http).expect(&context);
        assert_eq!(userinfo, http_url.userinfo, "{context}");
        assert_eq!(host, http_url.host, "{context}");
        assert_eq!(is_ipv6, http_url.is_ipv6, "{context}");
        assert_eq!(specified_port, http_url.specified_port, "{context}");
        assert_eq!(port, http_url.port, "{context}");
    }
}

// Ported from tdutils/test/HttpUrl.cpp,
// test_parse_url(const td::string &url, td::Slice error_message).
fn test_parse_url_fails(url: &[u8], error_message: &str) {
    for query in [b"".as_slice(), b"/.com", b"#", b"?t=1"] {
        let url = [url, query].concat();
        let context = url.escape_ascii().to_string();
        let error = parse_url(&url, Protocol::Http).expect_err(&context);
        assert_eq!(error_message.as_bytes(), error.message(), "{context}");
    }
}

// Ported from tdutils/test/HttpUrl.cpp, TEST(HttpUrl, parse_url).
#[test]
fn http_url_parse_url() {
    test_parse_url(
        b"http://localhost:8080",
        b"",
        b"localhost",
        false,
        8080,
        8080,
    );
    test_parse_url(
        b"http://lOcAlhOsT:8080",
        b"",
        b"localhost",
        false,
        8080,
        8080,
    );
    test_parse_url(
        b"http://UsEr:PaSs@lOcAlhOsT:8080",
        b"UsEr:PaSs",
        b"localhost",
        false,
        8080,
        8080,
    );
    test_parse_url(b"http://example.com", b"", b"example.com", false, 0, 80);
    test_parse_url(b"https://example.com", b"", b"example.com", false, 0, 443);
    test_parse_url(
        b"https://example.com:65535",
        b"",
        b"example.com",
        false,
        65535,
        65535,
    );
    test_parse_url(
        b"https://example.com:00000071",
        b"",
        b"example.com",
        false,
        71,
        71,
    );
    test_parse_url(b"example.com?://", b"", b"example.com", false, 0, 80);
    test_parse_url(b"example.com/://", b"", b"example.com", false, 0, 80);
    test_parse_url(b"example.com#://", b"", b"example.com", false, 0, 80);
    test_parse_url(b"@example.com#://", b"", b"example.com", false, 0, 80);
    test_parse_url(
        b"test@example.com#://",
        b"test",
        b"example.com",
        false,
        0,
        80,
    );
    test_parse_url(
        b"test:pass@example.com#://",
        b"test:pass",
        b"example.com",
        false,
        0,
        80,
    );
    test_parse_url(
        b"te%ffst:pa%8Dss@examp%9Ele.com#://",
        b"te%ffst:pa%8Dss",
        b"examp%9ele.com",
        false,
        0,
        80,
    );
    test_parse_url(
        b"http://[2001:db8:85a3:8d3:1319:8a2e:370:7348]",
        b"",
        b"[2001:db8:85a3:8d3:1319:8a2e:370:7348]",
        true,
        0,
        80,
    );
    test_parse_url(
        b"https://test@[2001:db8:85a3:8d3:1319:8a2e:370:7348]:443/",
        b"test",
        b"[2001:db8:85a3:8d3:1319:8a2e:370:7348]",
        true,
        443,
        443,
    );
    test_parse_url(
        b"http://[64:ff9b::255.255.255.255]",
        b"",
        b"[64:ff9b::255.255.255.255]",
        true,
        0,
        80,
    );
    test_parse_url(
        b"http://255.255.255.255",
        b"",
        b"255.255.255.255",
        false,
        0,
        80,
    );
    test_parse_url(
        b"http://255.255.255.com",
        b"",
        b"255.255.255.com",
        false,
        0,
        80,
    );
    test_parse_url(
        b"https://exam%00ple.com",
        b"",
        b"exam%00ple.com",
        false,
        0,
        443,
    );

    test_parse_url_fails(b"example.com://", "Unsupported URL protocol");
    test_parse_url_fails(
        b"https://example.com:65536",
        "Wrong port number specified in the URL",
    );
    test_parse_url_fails(
        b"https://example.com:0",
        "Wrong port number specified in the URL",
    );
    test_parse_url_fails(
        b"https://example.com:0x1",
        "Wrong port number specified in the URL",
    );
    test_parse_url_fails(
        b"https://example.com:",
        "Wrong port number specified in the URL",
    );
    test_parse_url_fails(
        b"https://example.com:-1",
        "Wrong port number specified in the URL",
    );
    test_parse_url_fails(b"example.com@://", "Wrong port number specified in the URL");
    test_parse_url_fails(b"example.com@:1//", "URL host is empty");
    test_parse_url_fails(b"example.com@.:1//", "Host is invalid");
    test_parse_url_fails(
        b"exam%0gple.com",
        "Wrong percent-encoded symbol in URL host",
    );
    test_parse_url_fails(
        b"a%g0b@example.com",
        "Wrong percent-encoded symbol in URL userinfo",
    );

    for c in 1..=255_u8 {
        if c == b'%' {
            continue;
        }
        if is_alnum(c) || c >= 128 || b".-_!$,~*'();&+=".contains(&c) {
            // An allowed character.
            test_parse_url(
                &[c, b'a', b'@', b'b', c],
                &[c, b'a'],
                &[b'b', to_lower(c)],
                false,
                0,
                80,
            );
        } else if c == b':' {
            // A character allowed in the userinfo.
            test_parse_url(
                &[c, b'a', b'@', b'b', c, b'1'],
                &[c, b'a'],
                b"b",
                false,
                1,
                1,
            );
            test_parse_url_fails(
                &[c, b'a', b'@', b'b', c],
                "Wrong port number specified in the URL",
            );
            test_parse_url(&[c, b'a', b'@', b'b'], &[c, b'a'], b"b", false, 0, 80);
        } else if c == b'#' || c == b'?' || c == b'/' {
            // A special disallowed character.
            test_parse_url_fails(&[c, b'a', b'@', b'b', c], "URL host is empty");
        } else if c == b'@' {
            // A special disallowed character.
            test_parse_url_fails(&[c, b'a', b'@', b'b', c], "URL host is empty");
            test_parse_url_fails(
                &[c, b'a', b'@', b'b', c, b'1'],
                "Disallowed character in URL userinfo",
            );
        } else {
            // A generic disallowed character.
            test_parse_url_fails(
                &[c, b'a', b'@', b'b', c],
                "Disallowed character in URL host",
            );
            test_parse_url_fails(&[b'a', b'@', b'b', c], "Disallowed character in URL host");
            test_parse_url_fails(
                &[c, b'a', b'@', b'b'],
                "Disallowed character in URL userinfo",
            );
        }
    }
}
