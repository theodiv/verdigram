// Ported from td/telegram/LinkManager.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::tdlib::user_id::UserId;
use crate::tdutils::http_url::{Protocol, parse_url};
use crate::tdutils::status::{Result, Status};
use crate::tdutils::strings::{
    begins_with, full_split, is_alnum, split, to_integer_safe, to_lower, to_lower_slice,
};
use crate::tdutils::utf8::check_utf8;

// Ported from td/telegram/LinkManager.cpp, tolower_begins_with().
fn tolower_begins_with(str: &[u8], prefix: &[u8]) -> bool {
    if prefix.len() > str.len() {
        return false;
    }
    for (&c, &prefix_c) in str.iter().zip(prefix) {
        if to_lower(c) != prefix_c {
            return false;
        }
    }
    true
}

// Ported from td/telegram/LinkManager.cpp, LinkManager::check_link().
pub(crate) fn check_link(
    link: &[u8],
    http_only: bool,
    https_only: bool,
    recorder: &mut Recorder,
) -> Result<Vec<u8>> {
    let error = match check_link_impl(link, http_only, https_only, recorder) {
        Ok(result) => return Ok(result),
        Err(error) => error,
    };
    if check_utf8(link) {
        Err(Status::error(
            400,
            [
                b"URL '".as_slice(),
                link,
                b"' is invalid: ",
                error.message(),
            ]
            .concat(),
        ))
    } else {
        Err(Status::error(
            400,
            [b"URL is invalid: ".as_slice(), error.message()].concat(),
        ))
    }
}

// Ported from td/telegram/LinkManager.cpp, LinkManager::check_link_impl().
fn check_link_impl(
    link: &[u8],
    http_only: bool,
    https_only: bool,
    recorder: &mut Recorder,
) -> Result<Vec<u8>> {
    let mut link = link;
    let mut is_tg = false;
    let mut is_ton = false;
    let mut is_tonsite = false;
    if tolower_begins_with(link, b"tg:") {
        link = link.get(3..).unwrap_or_default();
        is_tg = true;
    } else if tolower_begins_with(link, b"ton:") {
        link = link.get(4..).unwrap_or_default();
        is_ton = true;
    } else if tolower_begins_with(link, b"tonsite:") {
        link = link.get(8..).unwrap_or_default();
        is_tonsite = true;
    }
    if (is_tg || is_ton || is_tonsite) && begins_with(link, b"//") {
        link = link.get(2..).unwrap_or_default();
    }
    let http_url = parse_url(link, Protocol::Http, recorder)?;
    if https_only && (http_url.protocol != Protocol::Https || is_tg || is_ton || is_tonsite) {
        return Err(Status::error(0, "Only HTTPS links are allowed"));
    }
    if is_tg || is_ton || is_tonsite {
        if http_only {
            return Err(Status::error(0, "Only HTTP links are allowed"));
        }
        if tolower_begins_with(link, b"http://")
            || http_url.protocol == Protocol::Https
            || !http_url.userinfo.is_empty()
            || http_url.specified_port != 0
            || http_url.is_ipv6
        {
            return Err(Status::error(
                0,
                if is_tg {
                    "Wrong tg URL"
                } else {
                    "Wrong ton URL"
                },
            ));
        }

        let mut query = http_url.query.as_slice();
        if let [_, b'?', ..] = query {
            query = query.get(1..).unwrap_or_default();
        }
        for &c in &http_url.host {
            if !is_alnum(c) && c != b'-' && c != b'_' && !(is_tonsite && c == b'.') {
                return Err(Status::error(0, "Unallowed characters in URL host"));
            }
        }
        let scheme: &[u8] = if is_tg {
            b"tg"
        } else if is_tonsite {
            b"tonsite"
        } else {
            b"ton"
        };
        return Ok([scheme, b"://", &http_url.host, query].concat());
    }

    if !http_url.host.contains(&b'.') && !http_url.is_ipv6 {
        return Err(Status::error(0, "Wrong HTTP URL"));
    }
    Ok(http_url.get_url())
}

// Ported from td/telegram/LinkManager.cpp, LinkManager::get_link_user_id().
pub(crate) fn get_link_user_id(url: &[u8]) -> UserId {
    let lower_cased_url = to_lower_slice(url);
    let mut url = lower_cased_url.as_slice();

    let link_scheme = b"tg:";
    if !begins_with(url, link_scheme) {
        return UserId::default();
    }
    url = url.get(link_scheme.len()..).unwrap_or_default();
    if begins_with(url, b"//") {
        url = url.get(2..).unwrap_or_default();
    }

    let host = b"user";
    if !begins_with(url, host) || url.get(host.len()).is_some_and(|c| !b"/?#".contains(c)) {
        return UserId::default();
    }
    url = url.get(host.len()..).unwrap_or_default();
    if begins_with(url, b"/") {
        url = url.get(1..).unwrap_or_default();
    }
    if !begins_with(url, b"?") {
        return UserId::default();
    }
    url = url.get(1..).unwrap_or_default();
    url = url.split(|&c| c == b'#').next().unwrap_or_default();

    for parameter in full_split(url, b'&', usize::MAX) {
        let (key, value) = split(parameter, b'=');
        if key == b"id" {
            let Ok(user_id) = to_integer_safe::<i64>(value) else {
                return UserId::default();
            };
            return UserId::new(user_id);
        }
    }
    UserId::default()
}

#[cfg(test)]
mod tests;
