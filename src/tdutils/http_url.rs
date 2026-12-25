// Ported from tdutils/td/utils/HttpUrl.h and tdutils/td/utils/HttpUrl.cpp of
// TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::{Recorder, c_str_at};
use crate::tdutils::ip_address::IpAddress;
use crate::tdutils::parser::ConstParser;
use crate::tdutils::status::{Result, Status};
use crate::tdutils::strings::{is_alnum, is_hex_digit, is_space, to_integer_safe, to_lower_slice};

// Ported from tdutils/td/utils/HttpUrl.h, HttpUrl::Protocol.
#[derive(Debug, PartialEq)]
pub(crate) enum Protocol {
    Http,
    Https,
}

// Ported from tdutils/td/utils/HttpUrl.h, HttpUrl.
#[derive(Debug)]
pub(crate) struct HttpUrl {
    pub(crate) protocol: Protocol,
    pub(crate) userinfo: Vec<u8>,
    pub(crate) host: Vec<u8>,
    pub(crate) is_ipv6: bool,
    pub(crate) specified_port: i32,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the tests read it, since a link check reads `specified_port`"
        )
    )]
    pub(crate) port: i32,
    pub(crate) query: Vec<u8>,
}

impl HttpUrl {
    // Ported from tdutils/td/utils/HttpUrl.cpp, HttpUrl::get_url().
    pub(crate) fn get_url(&self) -> Vec<u8> {
        let mut result = Vec::new();
        match self.protocol {
            Protocol::Http => result.extend_from_slice(b"http://"),
            Protocol::Https => result.extend_from_slice(b"https://"),
        }
        if !self.userinfo.is_empty() {
            result.extend_from_slice(&self.userinfo);
            result.push(b'@');
        }
        result.extend_from_slice(&self.host);
        if self.specified_port > 0 {
            result.push(b':');
            result.extend_from_slice(self.specified_port.to_string().as_bytes());
        }
        result.extend_from_slice(&self.query);
        result
    }
}

// Ported from tdutils/td/utils/HttpUrl.cpp, parse_url().
pub(crate) fn parse_url(
    url: &[u8],
    default_protocol: Protocol,
    recorder: &mut Recorder,
) -> Result<HttpUrl> {
    let mut parser = ConstParser::new(url);
    let protocol_str = to_lower_slice(parser.read_till_nofail(b":/?#@[]"));

    let protocol;
    if parser.try_skip(b"://") {
        if protocol_str == b"http" {
            protocol = Protocol::Http;
        } else if protocol_str == b"https" {
            protocol = Protocol::Https;
        } else {
            return Err(Status::error(0, "Unsupported URL protocol"));
        }
    } else {
        parser = ConstParser::new(url);
        protocol = default_protocol;
    }
    let userinfo_host_port = parser.read_till_nofail(b"/?#");

    let mut port = 0;
    // Upstream steps back from the last byte to the second, stopping at the
    // first ':', ']', or '@' it meets.
    let colon = userinfo_host_port
        .iter()
        .rposition(|&c| c == b':' || c == b']' || c == b'@')
        .filter(|&colon| colon > 0);
    let userinfo_host;
    if let Some((userinfo_host_part, [b':', port_slice @ ..])) =
        colon.and_then(|colon| userinfo_host_port.split_at_checked(colon))
    {
        let mut port_slice = port_slice;
        while let [b'0', rest @ ..] = port_slice {
            if rest.is_empty() {
                break;
            }
            port_slice = rest;
        }
        port = match to_integer_safe::<i32>(port_slice) {
            Ok(0) | Err(_) => -1,
            Ok(port) => port,
        };
        userinfo_host = userinfo_host_part;
    } else {
        userinfo_host = userinfo_host_port;
    }
    if !(0..=65535).contains(&port) {
        return Err(Status::error(0, "Wrong port number specified in the URL"));
    }

    let mut parts = userinfo_host.rsplitn(2, |&c| c == b'@');
    let host = parts.next().unwrap_or_default();
    let userinfo = parts.next().unwrap_or_default();

    let mut is_ipv6 = false;
    if let [b'[', .., b']'] = host {
        let mut ip_address = IpAddress::new();
        if ip_address.init_ipv6_port(host, 1, recorder).is_err() {
            return Err(Status::error(0, "Wrong IPv6 address specified in the URL"));
        }
        is_ipv6 = true;
    }
    if host.is_empty() {
        return Err(Status::error(0, "URL host is empty"));
    }
    if host == b"." {
        return Err(Status::error(0, "Host is invalid"));
    }

    let specified_port = port;
    if port == 0 {
        if protocol == Protocol::Http {
            port = 80;
        } else {
            port = 443;
        }
    }

    let mut query = parser.read_all();
    while let [rest @ .., last] = query {
        if !is_space(*last) {
            break;
        }
        query = rest;
    }
    if query.is_empty() {
        query = b"/";
    }
    let mut query_str = Vec::new();
    if query.first() != Some(&b'/') {
        query_str.push(b'/');
    }
    for &c in query {
        if c <= 0x20 {
            query_str.extend_from_slice(format!("%{c:02X}").as_bytes());
        } else {
            query_str.push(c);
        }
    }

    // Ported from tdutils/td/utils/HttpUrl.cpp, check_url_part in parse_url().
    fn check_url_part(part: &[u8], name: &str, allow_colon: bool) -> Result<()> {
        let mut i = 0;
        while i < part.len() {
            let mut c = c_str_at(part, i);
            if is_alnum(c)
                || c == b'.'
                || c == b'-'
                || c == b'_'
                || c == b'!'
                || c == b'$'
                || c == b','
                || c == b'~'
                || c == b'*'
                || c == b'\''
                || c == b'('
                || c == b')'
                || c == b';'
                || c == b'&'
                || c == b'+'
                || c == b'='
                || (allow_colon && c == b':')
            {
                i = i.wrapping_add(1);
                continue;
            }
            if c == b'%' {
                // Past the part's end, upstream reads the host's terminator,
                // or the '@' that follows the userinfo, where c_str_at() reads
                // 0: none of them is a hex digit.
                i = i.wrapping_add(1);
                c = c_str_at(part, i);
                if is_hex_digit(c) {
                    i = i.wrapping_add(1);
                    c = c_str_at(part, i);
                    if is_hex_digit(c) {
                        i = i.wrapping_add(1);
                        continue;
                    }
                }
                return Err(Status::error(
                    0,
                    format!("Wrong percent-encoded symbol in URL {name}"),
                ));
            }

            if c >= 128 {
                i = i.wrapping_add(1);
                continue;
            }
            return Err(Status::error(
                0,
                format!("Disallowed character in URL {name}"),
            ));
        }
        Ok(())
    }

    let host_str = to_lower_slice(host);
    if is_ipv6 {
        if let [_, inner @ .., _] = host_str.as_slice() {
            for &c in inner {
                if c == b':' || c.is_ascii_digit() || (b'a'..=b'f').contains(&c) || c == b'.' {
                    continue;
                }
                return Err(Status::error(0, "Wrong IPv6 URL host"));
            }
        }
    } else {
        check_url_part(&host_str, "host", false)?;
        check_url_part(userinfo, "userinfo", true)?;
    }

    Ok(HttpUrl {
        protocol,
        userinfo: userinfo.to_vec(),
        host: host_str,
        is_ipv6,
        specified_port,
        port,
        query: query_str,
    })
}

#[cfg(test)]
mod tests;
