// Ported from tdutils/td/utils/misc.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

//! String helpers: ASCII case, whitespace, and trimming, as tdutils defines
//! them.

// Ported from tdutils/td/utils/misc.h, to_lower(char c).
fn to_lower(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        return c.wrapping_sub(b'A').wrapping_add(b'a');
    }

    c
}

// Ported from tdutils/td/utils/misc.h, to_lower_inplace().
fn to_lower_inplace(slice: &mut [u8]) -> &mut [u8] {
    for c in slice.iter_mut() {
        *c = to_lower(*c);
    }
    slice
}

// Ported from tdutils/td/utils/misc.h, is_space().
fn is_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\r' || c == b'\n' || c == b'\0' || c == b'\x0b'
}

// Ported from tdutils/td/utils/misc.h, trim(), without the early return that
// spares copying a string with nothing to trim.
pub(crate) fn trim(str: &[u8]) -> &[u8] {
    let mut trimmed = str;
    while let [first, rest @ ..] = trimmed {
        if !is_space(*first) {
            break;
        }
        trimmed = rest;
    }
    while let [rest @ .., last] = trimmed {
        if !is_space(*last) {
            break;
        }
        trimmed = rest;
    }
    trimmed
}

#[cfg(test)]
mod tests;
