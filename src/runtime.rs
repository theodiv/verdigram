//! The stand-ins for what the pinned C++ code takes from its compiler and
//! standard library rather than from its source.

use std::cmp::Ordering;

/// Returns the byte of `str` at `index`, or 0 at its length and past it, where
/// C++ reads the terminator a `std::string` keeps after its last byte.
pub(crate) fn c_str_at(str: &[u8], index: usize) -> u8 {
    str.get(index).copied().unwrap_or(0)
}

/// Sorts `v` by `less`, a strict weak ordering, as `std::sort` does, but keeps
/// the elements that tie in their order, where `std::sort` leaves theirs to the
/// standard library.
pub(crate) fn sort<T>(v: &mut [T], less: impl Fn(&T, &T) -> bool) {
    v.sort_by(|a, b| {
        if less(a, b) {
            Ordering::Less
        } else if less(b, a) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
}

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
        sort(&mut v, |a, b| a.0 < b.0);
        assert_eq!(v, [(0, 'b'), (0, 'd'), (1, 'a'), (1, 'c')]);
    }
}
