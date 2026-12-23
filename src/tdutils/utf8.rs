// Ported from tdutils/td/utils/utf8.h and tdutils/td/utils/utf8.cpp of TDLib at
// the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use std::sync::LazyLock;

// Ported from tdutils/td/utils/utf8.h, is_utf8_character_first_code_unit().
pub(crate) fn is_utf8_character_first_code_unit(c: u8) -> bool {
    (c & 0xC0) != 0x80
}

// Ported from tdutils/td/utils/utf8.h, utf8_length().
pub(crate) fn utf8_length(str: &[u8]) -> usize {
    let mut result: usize = 0;
    for &c in str {
        result = result.wrapping_add(usize::from(is_utf8_character_first_code_unit(c)));
    }
    result
}

// Ported from tdutils/td/utils/utf8.h, utf8_truncate().
pub(crate) fn utf8_truncate(str: &[u8], mut length: usize) -> &[u8] {
    if str.len() > length {
        for (i, &c) in str.iter().enumerate() {
            if is_utf8_character_first_code_unit(c) {
                if length == 0 {
                    // A cut past the end keeps the whole text, as upstream's
                    // slices clamp it (tdutils/td/utils/Slice.h,
                    // Slice::substr()).
                    return str.get(..i).unwrap_or(str);
                } else {
                    length = length.wrapping_sub(1);
                }
            }
        }
    }
    str
}

// Ported from tdutils/td/utils/utf8.cpp, UTF8_REJECT, UTF8_ACCEPT,
//     UTF8_NEED_1, UTF8_NEED_2, UTF8_NEED_3, UTF8_AFTER_E0, UTF8_AFTER_ED,
//     UTF8_AFTER_F0, UTF8_AFTER_F4.
//
// The states of the shift-based DFA that checks UTF-8. A byte's transitions
// pack into a `u64`, which holds the next state for a state `S` in the 6 bits
// from bit `S`.
#[expect(dead_code, reason = "upstream names the state that no transition sets")]
const UTF8_REJECT: u32 = 0; // zero, so every transition left unset leads to it
const UTF8_ACCEPT: u32 = 6;
const UTF8_NEED_1: u32 = 12;
const UTF8_NEED_2: u32 = 18;
const UTF8_NEED_3: u32 = 24;
const UTF8_AFTER_E0: u32 = 30; // a continuation byte 0xA0-0xBF, then one more
const UTF8_AFTER_ED: u32 = 36; // a continuation byte 0x80-0x9F, then one more
const UTF8_AFTER_F0: u32 = 42; // a continuation byte 0x90-0xBF, then two more
const UTF8_AFTER_F4: u32 = 48; // a continuation byte 0x80-0x8F, then two more

// Ported from tdutils/td/utils/utf8.cpp, utf8_transition().
fn utf8_transition(from_state: u32, to_state: u32) -> u64 {
    u64::from(to_state) << from_state
}

// Ported from tdutils/td/utils/utf8.cpp, get_utf8_transitions().
fn get_utf8_transitions(c: u32) -> u64 {
    if c < 0x80 {
        return utf8_transition(UTF8_ACCEPT, UTF8_ACCEPT);
    }
    if c < 0xc0 {
        let mut result = utf8_transition(UTF8_NEED_1, UTF8_ACCEPT)
            | utf8_transition(UTF8_NEED_2, UTF8_NEED_1)
            | utf8_transition(UTF8_NEED_3, UTF8_NEED_2);
        if c < 0xa0 {
            result |= utf8_transition(UTF8_AFTER_ED, UTF8_NEED_1);
        } else {
            result |= utf8_transition(UTF8_AFTER_E0, UTF8_NEED_1);
        }
        if c < 0x90 {
            result |= utf8_transition(UTF8_AFTER_F4, UTF8_NEED_2);
        } else {
            result |= utf8_transition(UTF8_AFTER_F0, UTF8_NEED_2);
        }
        return result;
    }
    if c < 0xc2 {
        return 0; // overlong encoding
    }
    if c < 0xe0 {
        return utf8_transition(UTF8_ACCEPT, UTF8_NEED_1);
    }
    if c == 0xe0 {
        return utf8_transition(UTF8_ACCEPT, UTF8_AFTER_E0); // prevent overlong encoding
    }
    if c == 0xed {
        return utf8_transition(UTF8_ACCEPT, UTF8_AFTER_ED); // prevent surrogates
    }
    if c < 0xf0 {
        return utf8_transition(UTF8_ACCEPT, UTF8_NEED_2);
    }
    if c == 0xf0 {
        return utf8_transition(UTF8_ACCEPT, UTF8_AFTER_F0); // prevent overlong encoding
    }
    if c < 0xf4 {
        return utf8_transition(UTF8_ACCEPT, UTF8_NEED_3);
    }
    if c == 0xf4 {
        return utf8_transition(UTF8_ACCEPT, UTF8_AFTER_F4); // prevent code points after U+10FFFF
    }
    0
}

// Ported from tdutils/td/utils/utf8.cpp, Utf8Dfa.
struct Utf8Dfa {
    transitions: [u64; 256],
}

// Ported from tdutils/td/utils/utf8.cpp, get_utf8_dfa().
fn get_utf8_dfa() -> Utf8Dfa {
    let mut result = Utf8Dfa {
        transitions: [0; 256],
    };
    for (c, transition) in (0..).zip(&mut result.transitions) {
        *transition = get_utf8_transitions(c);
    }
    result
}

// Ported from tdutils/td/utils/utf8.cpp, check_utf8().
pub(crate) fn check_utf8(str: &[u8]) -> bool {
    // Built on first use: a table built at compile time, as upstream's
    // constexpr one is, would leave its builders unrun under coverage.
    static UTF8_DFA: LazyLock<Utf8Dfa> = LazyLock::new(get_utf8_dfa);
    let utf8_dfa = &*UTF8_DFA;

    // The lowest 6 bits of the state hold the DFA's state, and its other bits
    // are ignored; the transitions load apart from the state, so each byte
    // adds only a shift to the dependency chain.
    let mut data = str.chunks_exact(4);
    let mut state = u64::from(UTF8_ACCEPT);
    for chunk in &mut data {
        #[expect(
            clippy::indexing_slicing,
            reason = "a byte indexes one of the table's 256 entries"
        )]
        for &c in chunk {
            state = utf8_dfa.transitions[usize::from(c)] >> (state & 63);
        }
    }
    #[expect(
        clippy::indexing_slicing,
        reason = "a byte indexes one of the table's 256 entries"
    )]
    for &c in data.remainder() {
        state = utf8_dfa.transitions[usize::from(c)] >> (state & 63);
    }
    (state & 63) == u64::from(UTF8_ACCEPT)
}

// Ported from tdutils/td/utils/utf8.cpp, append_utf8_character_unsafe().
pub(crate) fn append_utf8_character_unsafe(str: &mut Vec<u8>, code: u32) {
    // Each push keeps its value's lowest byte, as upstream's
    // static_cast<unsigned char> does.
    let mut push = |value: u32| {
        let [byte, ..] = value.to_le_bytes();
        str.push(byte);
    };
    if code <= 0x7f {
        push(code);
    } else if code <= 0x7ff {
        push(0xc0 | (code >> 6));
        push(0x80 | (code & 0x3f));
    } else if code <= 0xffff {
        push(0xe0 | (code >> 12));
        push(0x80 | ((code >> 6) & 0x3f));
        push(0x80 | (code & 0x3f));
    } else {
        push(0xf0 | (code >> 18));
        push(0x80 | ((code >> 12) & 0x3f));
        push(0x80 | ((code >> 6) & 0x3f));
        push(0x80 | (code & 0x3f));
    }
}

// Ported from tdutils/td/utils/utf8.cpp, utf8_utf16_length().
pub(crate) fn utf8_utf16_length(str: &[u8]) -> usize {
    let mut result: usize = 0;
    for &c in str {
        result = result
            .wrapping_add(usize::from(is_utf8_character_first_code_unit(c)))
            .wrapping_add(usize::from((c & 0xf8) == 0xf0));
    }
    result
}

// Ported from tdutils/td/utils/utf8.cpp, utf8_utf16_truncate().
#[cfg(test)]
fn utf8_utf16_truncate(str: &[u8], mut length: usize) -> &[u8] {
    for (i, &c) in str.iter().enumerate() {
        if is_utf8_character_first_code_unit(c) {
            if length == 0 {
                return str.get(..i).unwrap_or(str);
            } else {
                length = length.wrapping_sub(1);
                if c >= 0xf0 {
                    // A character of four bytes takes a surrogate pair.
                    // A length that ends inside the pair wraps, as upstream's
                    // size_t does, and keeps the rest of the text.
                    length = length.wrapping_sub(1);
                }
            }
        }
    }
    str
}

// Ported from tdutils/td/utils/utf8.cpp,
// utf8_utf16_substr(Slice str, size_t offset).
#[cfg(test)]
fn utf8_utf16_substr_from(str: &[u8], offset: usize) -> &[u8] {
    if offset == 0 {
        return str;
    }
    let offset_pos = utf8_utf16_truncate(str, offset).len();
    str.get(offset_pos..).unwrap_or_default()
}

// Ported from tdutils/td/utils/utf8.cpp,
// utf8_utf16_substr(Slice str, size_t offset, size_t length).
// Only the tests call it, since the port leaves out each function that does
// upstream.
#[cfg(test)]
pub(crate) fn utf8_utf16_substr(str: &[u8], offset: usize, length: usize) -> &[u8] {
    utf8_utf16_truncate(utf8_utf16_substr_from(str, offset), length)
}

#[cfg(test)]
mod tests;
