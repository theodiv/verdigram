use super::*;

#[test]
fn check_link_keeps_to_the_scheme_its_flags_allow() {
    // Each case holds its name, the link, http_only, https_only, and the link
    // checked.
    type Case = (&'static str, &'static [u8], bool, bool, &'static [u8]);

    let cases: &[Case] = &[
        (
            "an HTTP link, HTTP only",
            b"http://example.com",
            true,
            false,
            b"http://example.com/",
        ),
        (
            "an HTTPS link, HTTPS only",
            b"https://example.com",
            false,
            true,
            b"https://example.com/",
        ),
    ];
    for (case, link, http_only, https_only, expected) in cases {
        let result = check_link(link, *http_only, *https_only).expect(case);
        assert_eq!(result, *expected, "{case}");
    }
}

#[test]
fn check_link_refuses_with_the_link_where_it_is_utf8() {
    // Each case holds its name, the link, http_only, https_only, and the
    // error's message.
    type Case = (&'static str, &'static [u8], bool, bool, &'static [u8]);

    let cases: &[Case] = &[
        (
            "a tg link, HTTP only",
            b"tg://resolve",
            true,
            false,
            b"URL 'tg://resolve' is invalid: Only HTTP links are allowed",
        ),
        (
            "an HTTP link, HTTPS only",
            b"http://example.com",
            false,
            true,
            b"URL 'http://example.com' is invalid: Only HTTPS links are allowed",
        ),
        (
            "a tg link, HTTPS only",
            b"tg://resolve",
            false,
            true,
            b"URL 'tg://resolve' is invalid: Only HTTPS links are allowed",
        ),
        (
            "a ton link with a port",
            b"ton://example:1",
            false,
            false,
            b"URL 'ton://example:1' is invalid: Wrong ton URL",
        ),
        (
            "a link that is no UTF-8",
            b"http://\xff",
            false,
            false,
            b"URL is invalid: Wrong HTTP URL",
        ),
        (
            "a zero in the link, where the message ends",
            b"tg:\0",
            false,
            false,
            b"URL 'tg:",
        ),
    ];
    for (case, link, http_only, https_only, message) in cases {
        let status = check_link(link, *http_only, *https_only).expect_err(case);
        assert_eq!((status.code(), status.message()), (400, *message), "{case}");
    }
}

#[test]
fn get_link_user_id_reads_the_id_of_a_tg_user_link() {
    let cases: &[(&str, &[u8], i64)] = &[
        ("a tg user link", b"tg://user?id=123", 123),
        ("capitals", b"TG:USER?ID=123", 123),
        ("a slash before the query", b"tg:user/?id=1", 1),
        ("a fragment", b"tg://user?id=1#a", 1),
        ("another parameter first", b"tg://user?x&a=b&id=7", 7),
        ("a second id", b"tg://user?id=1&id=2", 1),
        ("a negative id", b"tg://user?id=-5", -5),
    ];
    for (case, url, expected) in cases {
        assert_eq!(get_link_user_id(url), UserId::new(*expected), "{case}");
    }
}

#[test]
fn get_link_user_id_answers_no_user_for_any_other_link() {
    let cases: &[(&str, &[u8])] = &[
        ("an HTTPS link", b"https://t.me/user?id=1"),
        ("another host", b"tg://users?id=1"),
        ("no query", b"tg://user"),
        ("a fragment before the query", b"tg://user#?id=1"),
        ("no id", b"tg://user?user_id=1"),
        ("an empty id", b"tg://user?id="),
        ("leading zeros", b"tg://user?id=007"),
        ("an id past int64", b"tg://user?id=9223372036854775808"),
    ];
    for (case, url) in cases {
        assert_eq!(get_link_user_id(url), UserId::default(), "{case}");
    }
}
