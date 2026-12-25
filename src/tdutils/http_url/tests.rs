use super::*;

#[test]
fn get_url_writes_each_part_parse_url_read() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        (
            "each part",
            b"HTTPS://User:Pass@Example.com:8443/a?b#c",
            b"https://User:Pass@example.com:8443/a?b#c",
        ),
        (
            "a default port, written as given",
            b"http://example.com:80",
            b"http://example.com:80/",
        ),
        (
            "control bytes and spaces in the query",
            b"example.com/a b\x01c\x7f\t ",
            b"http://example.com/a%20b%01c\x7f",
        ),
        (
            "a byte past ASCII in the query",
            b"example.com/\xff",
            b"http://example.com/\xff",
        ),
    ];
    for (case, url, expected) in cases {
        let http_url = parse_url(url, Protocol::Http, &mut Recorder::default()).expect(case);
        assert_eq!(http_url.get_url(), *expected, "{case}");
    }
}

#[test]
fn parse_url_takes_the_default_protocol_without_one() {
    let http_url =
        parse_url(b"example.com", Protocol::Https, &mut Recorder::default()).expect("a host");
    assert_eq!(http_url.protocol, Protocol::Https);
    assert_eq!(http_url.port, 443);
}

#[test]
fn parse_url_refuses_an_ipv6_host_it_cannot_take() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        (
            "an address inet_pton refuses",
            b"http://[::g]",
            b"Wrong IPv6 address specified in the URL",
        ),
        (
            "a zero, after which inet_pton reads nothing",
            b"http://[::1\0]",
            b"Wrong IPv6 URL host",
        ),
    ];
    for (case, url, message) in cases {
        let status = parse_url(url, Protocol::Http, &mut Recorder::default()).expect_err(case);
        assert_eq!((status.code(), status.message()), (0, *message), "{case}");
    }
}
