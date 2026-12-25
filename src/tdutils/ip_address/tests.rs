use super::*;

#[test]
fn init_ipv6_port_takes_an_address_with_or_without_brackets() {
    let cases: &[(&str, &[u8])] = &[("brackets", b"[::1]"), ("no brackets", b"::1")];
    for (case, ipv6) in cases {
        let mut ip_address = IpAddress::new();
        ip_address
            .init_ipv6_port(ipv6, 65535, &mut Recorder::default())
            .expect(case);
        assert!(ip_address.is_valid, "{case}");
        assert_eq!(
            ip_address.ipv6_addr,
            SocketAddrV6::new(Ipv6Addr::LOCALHOST, 65535, 0, 0),
            "{case}"
        );
    }
}

#[test]
fn init_ipv6_port_refuses_a_port_or_an_address_it_cannot_take() {
    let cases: &[(&str, &[u8], i32, &[u8])] = &[
        ("port 0", b"[::1]", 0, b"Invalid [IPv6 address port=0]"),
        (
            "a port past u16",
            b"[::1]",
            65536,
            b"Invalid [IPv6 address port=65536]",
        ),
        (
            "empty brackets, which stay",
            b"[]",
            1,
            b"Failed inet_pton(AF_INET6, [])",
        ),
        (
            "a byte past ASCII, which the message keeps",
            b"[\xff]",
            1,
            b"Failed inet_pton(AF_INET6, \xff)",
        ),
    ];
    for (case, ipv6, port, message) in cases {
        let mut ip_address = IpAddress::new();
        ip_address.is_valid = true;
        let status = ip_address
            .init_ipv6_port(ipv6, *port, &mut Recorder::default())
            .expect_err(case);
        assert_eq!((status.code(), status.message()), (0, *message), "{case}");
        assert!(!ip_address.is_valid, "{case}");
    }
}
