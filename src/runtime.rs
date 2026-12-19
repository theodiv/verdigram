//! The stand-ins for what the pinned C++ code takes from its compiler and
//! standard library rather than from its source.

/// Returns the byte of `str` at `index`, or 0 at its length and past it, where
/// C++ reads the terminator a `std::string` keeps after its last byte.
pub(crate) fn c_str_at(str: &[u8], index: usize) -> u8 {
    str.get(index).copied().unwrap_or(0)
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
}
