// Ported from tdutils/td/utils/misc.h and tdutils/td/utils/misc.cpp of TDLib at
// the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::{Signed, Unsigned};
use crate::tdutils::status::{Result, Status};
use crate::tdutils::utf8::check_utf8;

// Ported from tdutils/td/utils/misc.h, split().
pub(crate) fn split(s: &[u8], delimiter: u8) -> (&[u8], &[u8]) {
    let mut parts = s.splitn(2, |&c| c == delimiter);
    (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    )
}

// Ported from tdutils/td/utils/misc.h, full_split().
pub(crate) fn full_split(s: &[u8], delimiter: u8, max_parts: usize) -> Vec<&[u8]> {
    let mut result = Vec::new();
    if s.is_empty() {
        return result;
    }
    let mut s = s;
    while result.len().wrapping_add(1) < max_parts {
        let mut parts = s.splitn(2, |&c| c == delimiter);
        let (Some(part), Some(rest)) = (parts.next(), parts.next()) else {
            break;
        };
        result.push(part);
        s = rest;
    }
    result.push(s);
    result
}

// Ported from tdutils/td/utils/misc.h, begins_with().
pub(crate) fn begins_with(str: &[u8], prefix: &[u8]) -> bool {
    str.starts_with(prefix)
}

// Ported from tdutils/td/utils/misc.h, to_lower(char c).
pub(crate) fn to_lower(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        return c.wrapping_sub(b'A').wrapping_add(b'a');
    }

    c
}

// Ported from tdutils/td/utils/misc.h, to_lower_inplace().
pub(crate) fn to_lower_inplace(slice: &mut [u8]) -> &mut [u8] {
    for c in slice.iter_mut() {
        *c = to_lower(*c);
    }
    slice
}

// Ported from tdutils/td/utils/misc.h, to_lower(Slice slice).
pub(crate) fn to_lower_slice(slice: &[u8]) -> Vec<u8> {
    let mut result = slice.to_vec();
    to_lower_inplace(&mut result);
    result
}

// Ported from tdutils/td/utils/misc.h, is_space().
pub(crate) fn is_space(c: u8) -> bool {
    c == b' ' || c == b'\t' || c == b'\r' || c == b'\n' || c == b'\0' || c == b'\x0b'
}

// Ported from tdutils/td/utils/misc.h, is_alpha().
pub(crate) fn is_alpha(c: u8) -> bool {
    let c = c | 0x20;
    c.is_ascii_lowercase()
}

// Ported from tdutils/td/utils/misc.h, is_digit().
pub(crate) fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

// Ported from tdutils/td/utils/misc.h, is_alnum().
pub(crate) fn is_alnum(c: u8) -> bool {
    is_alpha(c) || is_digit(c)
}

// Ported from tdutils/td/utils/misc.h, is_hex_digit().
pub(crate) fn is_hex_digit(c: u8) -> bool {
    if is_digit(c) {
        return true;
    }
    let c = c | 0x20;
    (b'a'..=b'f').contains(&c)
}

// Ported from tdutils/td/utils/misc.h, trim(), without its early return.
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

// Ported from tdutils/td/utils/misc.h, to_integer(), for a signed type.
pub(crate) fn to_integer<T: Signed>(str: &[u8]) -> T {
    let mut integer_value = T::Unsigned::from(0);
    let mut begin = str;
    let mut is_negative = false;
    if let [b'-', rest @ ..] = begin {
        is_negative = true;
        begin = rest;
    }
    for &c in begin.iter().take_while(|&&c| is_digit(c)) {
        integer_value = integer_value
            .wrapping_mul(T::Unsigned::from(10))
            .wrapping_add(T::Unsigned::from(c.wrapping_sub(b'0')));
    }
    if integer_value > T::MAX_UNSIGNED {
        integer_value = (!integer_value).wrapping_add(T::Unsigned::from(1));
        is_negative = !is_negative;

        if integer_value > T::MAX_UNSIGNED {
            return T::MIN;
        }
    }

    if is_negative {
        T::from_unsigned(integer_value).wrapping_neg()
    } else {
        T::from_unsigned(integer_value)
    }
}

// Ported from tdutils/td/utils/misc.h, to_integer_safe().
pub(crate) fn to_integer_safe<T: Signed>(str: &[u8]) -> Result<T> {
    let res = to_integer::<T>(str);
    if res.to_string().as_bytes() != str {
        return Err(get_to_integer_safe_error(str));
    }
    Ok(res)
}

// Ported from tdutils/td/utils/misc.h, hex_to_int().
pub(crate) fn hex_to_int(c: u8) -> i32 {
    if is_digit(c) {
        return i32::from(c.wrapping_sub(b'0'));
    }
    let c = c | 0x20;
    if (b'a'..=b'f').contains(&c) {
        return i32::from(c.wrapping_sub(b'a').wrapping_add(10));
    }
    16
}

// Ported from tdutils/td/utils/misc.cpp, get_to_integer_safe_error().
fn get_to_integer_safe_error(str: &[u8]) -> Status {
    if !check_utf8(str) {
        return Status::error(0, "Strings must be encoded in UTF-8");
    }
    Status::error(
        0,
        [
            b"Can't parse as an integer string \"".as_slice(),
            str,
            b"\"",
        ]
        .concat(),
    )
}

#[cfg(test)]
mod tests;
