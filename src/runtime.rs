use std::cmp::Ordering;
use std::fmt;
use std::net::Ipv6Addr;
use std::ops::Not;

/// Returns the byte of `str` at `index`, or 0 at its length and past it, where
/// C++ reads the terminator a `std::string` keeps after its last byte.
pub(crate) fn c_str_at(str: &[u8], index: usize) -> u8 {
    str.get(index).copied().unwrap_or(0)
}

/// Sorts `v` by `less`, a strict weak ordering, as `std::sort` does, but keeps
/// the elements that tie in their order, where `std::sort` leaves theirs to the
/// standard library, and raises [`Event::TieOrder`] where elements that tie
/// differ.
pub(crate) fn sort<T: PartialEq>(
    v: &mut [T],
    less: impl Fn(&T, &T) -> bool,
    recorder: &mut Recorder,
) {
    v.sort_by(|a, b| {
        if less(a, b) {
            Ordering::Less
        } else if less(b, a) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    if v.iter()
        .zip(v.iter().skip(1))
        .any(|(a, b)| !less(a, b) && a != b)
    {
        recorder.raise(Event::TieOrder);
    }
}

#[derive(Default)]
pub(crate) struct Recorder {
    events: Vec<Event>,
}

impl Recorder {
    pub(crate) fn raise(&mut self, event: Event) {
        self.events.push(event);
    }

    pub(crate) fn events(&self) -> &[Event] {
        &self.events
    }
}

/// A point where another build of the pinned server may answer otherwise than
/// a stand-in.
#[derive(PartialEq)]
pub(crate) enum Event {
    Ipv6Host,
    TieOrder,
}

/// Parses `src` up to its first 0 as an IPv6 address, as glibc's and musl's
/// `inet_pton` do, and raises [`Event::Ipv6Host`] where it refuses an address
/// that macOS's or Windows's `inet_pton` parses.
pub(crate) fn inet_pton_ipv6(src: &[u8], recorder: &mut Recorder) -> Option<Ipv6Addr> {
    let end = src.iter().position(|&c| c == 0).unwrap_or(src.len());
    let src = src.get(..end)?;
    let addr = parse_ipv6(src);
    if addr.is_none() && parse_ipv6(&lenient_form(src)).is_some() {
        recorder.raise(Event::Ipv6Host);
    }
    addr
}

fn parse_ipv6(src: &[u8]) -> Option<Ipv6Addr> {
    std::str::from_utf8(src).ok()?.parse().ok()
}

/// Returns `src` without a zone after its one `%`, and with each hex group of
/// more than four digits and each IPv4 octet without its leading zeros.
fn lenient_form(src: &[u8]) -> Vec<u8> {
    let mut parts = src.split(|&c| c == b'%');
    let address = match (parts.next(), parts.next(), parts.next()) {
        (Some(address), Some(_), None) => address,
        _ => src,
    };
    let groups: Vec<Vec<u8>> = address
        .split(|&c| c == b':')
        .map(|group| {
            if group.contains(&b'.') {
                let octets: Vec<&[u8]> = group
                    .split(|&c| c == b'.')
                    .map(|octet| {
                        if octet.iter().all(u8::is_ascii_digit) {
                            without_leading_zeros(octet)
                        } else {
                            octet
                        }
                    })
                    .collect();
                octets.join(&b'.')
            } else if group.len() > 4 && group.iter().all(u8::is_ascii_hexdigit) {
                without_leading_zeros(group).to_vec()
            } else {
                group.to_vec()
            }
        })
        .collect();
    groups.join(&b':')
}

fn without_leading_zeros(mut digits: &[u8]) -> &[u8] {
    while let [b'0', rest @ ..] = digits {
        if rest.is_empty() {
            break;
        }
        digits = rest;
    }
    digits
}

/// A signed integer type, with the unsigned type of its width, which
/// `std::make_unsigned` gives it, and the limits `std::numeric_limits` gives.
pub(crate) trait Signed: Copy + fmt::Display {
    type Unsigned: Unsigned;

    const MIN: Self;
    /// The greatest value, in the unsigned type.
    const MAX_UNSIGNED: Self::Unsigned;

    /// Converts a value no greater than the greatest one, as `static_cast`
    /// does.
    fn from_unsigned(value: Self::Unsigned) -> Self;
    fn wrapping_neg(self) -> Self;
}

/// An unsigned integer type, whose arithmetic wraps in C++.
pub(crate) trait Unsigned: Copy + PartialOrd + From<u8> + Not<Output = Self> {
    fn wrapping_add(self, rhs: Self) -> Self;
    fn wrapping_mul(self, rhs: Self) -> Self;
}

macro_rules! integer_types {
    ($($signed:ty: $unsigned:ty),*) => {$(
        impl Signed for $signed {
            type Unsigned = $unsigned;

            const MIN: Self = <$signed>::MIN;
            const MAX_UNSIGNED: $unsigned = <$signed>::MAX.unsigned_abs();

            fn from_unsigned(value: $unsigned) -> Self {
                Self::from_ne_bytes(value.to_ne_bytes())
            }

            fn wrapping_neg(self) -> Self {
                <$signed>::wrapping_neg(self)
            }
        }

        impl Unsigned for $unsigned {
            fn wrapping_add(self, rhs: Self) -> Self {
                <$unsigned>::wrapping_add(self, rhs)
            }

            fn wrapping_mul(self, rhs: Self) -> Self {
                <$unsigned>::wrapping_mul(self, rhs)
            }
        }
    )*};
}

integer_types!(i32: u32, i64: u64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_str_at_reads_each_byte_then_the_terminator() {
        let cases: &[(&str, &[u8], usize, u8)] = &[
            ("the first byte", b"ab", 0, b'a'),
            ("the last byte", b"ab", 1, b'b'),
            ("the length", b"ab", 2, 0),
            ("past the length", b"ab", 3, 0),
            ("an empty string", b"", 0, 0),
        ];
        for (case, str, index, expected) in cases {
            assert_eq!(c_str_at(str, *index), *expected, "{case}");
        }
    }

    #[test]
    fn sort_keeps_the_elements_that_tie_in_their_order() {
        let mut v = [(1, 'a'), (0, 'b'), (1, 'c'), (0, 'd')];
        sort(&mut v, |a, b| a.0 < b.0, &mut Recorder::default());
        assert_eq!(v, [(0, 'b'), (0, 'd'), (1, 'a'), (1, 'c')]);
    }

    #[test]
    fn inet_pton_ipv6_parses_up_to_the_first_zero() {
        let cases: &[(&str, &[u8], Option<Ipv6Addr>)] = &[
            ("the loopback address", b"::1", Some(Ipv6Addr::LOCALHOST)),
            (
                "the unspecified address",
                b"::",
                Some(Ipv6Addr::UNSPECIFIED),
            ),
            (
                "an address that ends in IPv4",
                b"64:ff9b::255.255.255.255",
                Some(Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, 0xffff, 0xffff)),
            ),
            (
                "a zero after an address",
                b"::1\0junk",
                Some(Ipv6Addr::LOCALHOST),
            ),
            ("a zero first", b"\0::1", None),
            ("an empty string", b"", None),
            ("brackets", b"[::1]", None),
            ("an IPv4 address", b"127.0.0.1", None),
            ("a byte past ASCII", b"::1\xff", None),
        ];
        for (case, src, expected) in cases {
            assert_eq!(
                inet_pton_ipv6(src, &mut Recorder::default()),
                *expected,
                "{case}"
            );
        }
    }
}
