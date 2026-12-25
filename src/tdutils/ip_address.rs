// Ported from tdutils/td/utils/port/IPAddress.h and
// tdutils/td/utils/port/IPAddress.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use std::net::{Ipv6Addr, SocketAddrV6};

use crate::runtime::{Recorder, inet_pton_ipv6};
use crate::tdutils::status::{Result, Status};

// Ported from tdutils/td/utils/port/IPAddress.h, IPAddress, with the IPv6
// address alone of its union.
pub(crate) struct IpAddress {
    ipv6_addr: SocketAddrV6,
    is_valid: bool,
}

impl IpAddress {
    // Ported from tdutils/td/utils/port/IPAddress.cpp, IPAddress::IPAddress().
    pub(crate) fn new() -> Self {
        Self {
            ipv6_addr: SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0),
            is_valid: false,
        }
    }

    // Ported from tdutils/td/utils/port/IPAddress.cpp,
    // IPAddress::init_ipv6_port().
    pub(crate) fn init_ipv6_port(
        &mut self,
        ipv6: &[u8],
        port: i32,
        recorder: &mut Recorder,
    ) -> Result<()> {
        self.is_valid = false;
        if !(1..(1 << 16)).contains(&port) {
            return Err(Status::error(
                0,
                format!("Invalid [IPv6 address port={port}]"),
            ));
        }
        let ipv6 = match ipv6 {
            [b'[', ipv6_plain @ .., b']'] if ipv6.len() > 2 => ipv6_plain,
            _ => ipv6,
        };
        self.ipv6_addr = SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 0, 0, 0);
        // The check above keeps the port within u16.
        self.ipv6_addr
            .set_port(u16::try_from(port).unwrap_or(u16::MAX));
        let Some(addr) = inet_pton_ipv6(ipv6, recorder) else {
            // Upstream reports a socket error where inet_pton() answers -1,
            // which it does for an address family it lacks, never for
            // AF_INET6.
            return Err(Status::error(
                0,
                [b"Failed inet_pton(AF_INET6, ".as_slice(), ipv6, b")"].concat(),
            ));
        };
        self.ipv6_addr.set_ip(addr);
        self.is_valid = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
