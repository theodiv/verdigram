// Ported from td/telegram/misc.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

//! Control characters, bidirectional marks, and empty characters in input
//! strings, as TDLib cleans them.

use std::sync::LazyLock;

use crate::runtime::c_str_at;
use crate::tdutils::strings::trim;
use crate::tdutils::utf8::{check_utf8, is_utf8_character_first_code_unit, utf8_truncate};

// Ported from td/telegram/misc.cpp, replace_offending_characters().
pub(crate) fn replace_offending_characters(str: &mut [u8]) {
    // "(\xe2\x80\x8f|\xe2\x80\x8e){N}(\xe2\x80\x8f|\xe2\x80\x8e)" ->
    // "(\xe2\x80\x8c){N}$2"
    let mut pos: usize = 0;
    while pos < str.len() {
        if c_str_at(str, pos) == 0xe2
            && c_str_at(str, pos.wrapping_add(1)) == 0x80
            && (c_str_at(str, pos.wrapping_add(2)) == 0x8e
                || c_str_at(str, pos.wrapping_add(2)) == 0x8f)
        {
            while c_str_at(str, pos.wrapping_add(3)) == 0xe2
                && c_str_at(str, pos.wrapping_add(4)) == 0x80
                && (c_str_at(str, pos.wrapping_add(5)) == 0x8e
                    || c_str_at(str, pos.wrapping_add(5)) == 0x8f)
            {
                if let Some(c) = str.get_mut(pos.wrapping_add(2)) {
                    *c = 0x8c;
                }
                pos = pos.wrapping_add(3);
            }
            pos = pos.wrapping_add(2);
        }
        pos = pos.wrapping_add(1);
    }
}

// Ported from td/telegram/misc.cpp, clean_input_string().
pub(crate) fn clean_input_string(str: &mut Vec<u8>) -> bool {
    const LENGTH_LIMIT: usize = 35000; // server-side limit
    if !check_utf8(str) {
        return false;
    }

    let str_size = str.len();
    let mut new_size: usize = 0;
    let mut pos: usize = 0;
    while pos < str_size {
        let c = c_str_at(str, pos);
        match c {
            // Control characters become spaces, but for '\n', which stays, and
            // '\r', which goes.
            0..=9 | 11 | 12 | 14..=32 => {
                if let Some(slot) = str.get_mut(new_size) {
                    *slot = b' ';
                }
                new_size = new_size.wrapping_add(1);
            }
            b'\r' => {}
            _ => 'default: {
                // Remove \xe2\x80[\xa8-\xae].
                if c == 0xe2 && pos.wrapping_add(2) < str_size {
                    let mut next = c_str_at(str, pos.wrapping_add(1));
                    if next == 0x80 {
                        next = c_str_at(str, pos.wrapping_add(2));
                        if (0xa8..=0xae).contains(&next) {
                            pos = pos.wrapping_add(2);
                            break 'default;
                        }
                    }
                }
                // Remove the vertical lines \xcc[\xb3\xbf\x8a].
                if c == 0xcc && pos.wrapping_add(1) < str_size {
                    let next = c_str_at(str, pos.wrapping_add(1));
                    if next == 0xb3 || next == 0xbf || next == 0x8a {
                        pos = pos.wrapping_add(1);
                        break 'default;
                    }
                }

                if let Some(slot) = str.get_mut(new_size) {
                    *slot = c;
                }
                new_size = new_size.wrapping_add(1);
            }
        }
        if new_size >= LENGTH_LIMIT - 3
            && is_utf8_character_first_code_unit(c_str_at(str, new_size.wrapping_sub(1)))
        {
            new_size = new_size.wrapping_sub(1);
            break;
        }
        pos = pos.wrapping_add(1);
    }

    str.truncate(new_size);

    replace_offending_characters(str);

    true
}

// Ported from td/telegram/misc.cpp,
// space_characters in strip_empty_characters().
const SPACE_CHARACTERS: [&str; 19] = [
    "\u{1680}", "\u{180E}", "\u{2000}", "\u{2001}", "\u{2002}", "\u{2003}", "\u{2004}", "\u{2005}",
    "\u{2006}", "\u{2007}", "\u{2008}", "\u{2009}", "\u{200A}", "\u{202E}", "\u{202F}", "\u{205F}",
    "\u{2800}", "\u{3000}", "\u{FFFC}",
];

// Ported from td/telegram/misc.cpp, strip_empty_characters().
pub(crate) fn strip_empty_characters(
    mut str: Vec<u8>,
    max_length: usize,
    strip_rtlo: bool,
) -> Vec<u8> {
    // Built on first use, as upstream's static is.
    static CAN_BE_FIRST: LazyLock<[bool; 256]> = LazyLock::new(|| {
        let mut can_be_first = [false; 256];
        for space_ch in SPACE_CHARACTERS {
            // Upstream asserts CHECK(std::strlen(space_ch) == 3), which each
            // entry's three bytes keep.
            let first = c_str_at(space_ch.as_bytes(), 0);
            if let Some(entry) = can_be_first.get_mut(usize::from(first)) {
                *entry = true;
            }
        }
        if let Some(entry) = can_be_first.get_mut(0xF3) {
            *entry = true;
        }
        can_be_first
    });
    // Upstream asserts CHECK(can_be_first_inited), which the table's first
    // use keeps.
    let can_be_first = |c: u8| CAN_BE_FIRST.get(usize::from(c)) == Some(&true);

    // Each space character becomes a space.
    let mut i: usize = 0;
    while i < str.len() && !can_be_first(c_str_at(&str, i)) {
        i = i.wrapping_add(1);
    }
    let mut new_len = i;
    while i < str.len() {
        if can_be_first(c_str_at(&str, i)) && i.wrapping_add(3) <= str.len() {
            if c_str_at(&str, i) == 0xF3 {
                if c_str_at(&str, i.wrapping_add(1)) == 0xA0
                    && (c_str_at(&str, i.wrapping_add(2)) & 0xFE) == 0x80
                    && i.wrapping_add(4) <= str.len()
                {
                    if let Some(c) = str.get_mut(new_len) {
                        *c = b' ';
                    }
                    new_len = new_len.wrapping_add(1);
                    i = i.wrapping_add(4);
                    continue;
                }
            } else {
                let mut found = false;
                for space_ch in SPACE_CHARACTERS {
                    let space_ch = space_ch.as_bytes();
                    if c_str_at(space_ch, 0) == c_str_at(&str, i)
                        && c_str_at(space_ch, 1) == c_str_at(&str, i.wrapping_add(1))
                        && c_str_at(space_ch, 2) == c_str_at(&str, i.wrapping_add(2))
                    {
                        if c_str_at(&str, i.wrapping_add(2)) != 0xAE
                            || c_str_at(&str, i.wrapping_add(1)) != 0x80
                            || c_str_at(&str, i) != 0xE2
                            || strip_rtlo
                        {
                            found = true;
                        }
                        break;
                    }
                }
                if found {
                    if let Some(c) = str.get_mut(new_len) {
                        *c = b' ';
                    }
                    new_len = new_len.wrapping_add(1);
                    i = i.wrapping_add(3);
                    continue;
                }
            }
        }
        let c = c_str_at(&str, i);
        if let Some(slot) = str.get_mut(new_len) {
            *slot = c;
        }
        new_len = new_len.wrapping_add(1);
        i = i.wrapping_add(1);
    }
    let trimmed = trim(utf8_truncate(
        trim(str.get(..new_len).unwrap_or_default()),
        max_length,
    ));

    // The text is empty if it holds nothing but spaces, line feeds, and the
    // empty characters: U+200B to U+200F (E2 80 8B to E2 80 8F), U+202E
    // (E2 80 AE), U+FEFF (EF BB BF), and U+00A0 (C2 A0).
    //
    // Past `trimmed`'s end, upstream reads on into the string, where this reads
    // 0; either read ends in returning `trimmed`, since a check that takes a
    // byte past the end moves `i` beyond the end.
    i = 0;
    loop {
        if i == trimmed.len() {
            return Vec::new();
        }

        if c_str_at(trimmed, i) == b' ' || c_str_at(trimmed, i) == b'\n' {
            i = i.wrapping_add(1);
            continue;
        }
        if c_str_at(trimmed, i) == 0xE2 && c_str_at(trimmed, i.wrapping_add(1)) == 0x80 {
            let next = c_str_at(trimmed, i.wrapping_add(2));
            if (0x8B..=0x8F).contains(&next) || next == 0xAE {
                i = i.wrapping_add(3);
                continue;
            }
        }
        if c_str_at(trimmed, i) == 0xEF
            && c_str_at(trimmed, i.wrapping_add(1)) == 0xBB
            && c_str_at(trimmed, i.wrapping_add(2)) == 0xBF
        {
            i = i.wrapping_add(3);
            continue;
        }
        if c_str_at(trimmed, i) == 0xC2 && c_str_at(trimmed, i.wrapping_add(1)) == 0xA0 {
            i = i.wrapping_add(2);
            continue;
        }
        break;
    }
    trimmed.to_vec()
}

// Ported from td/telegram/misc.cpp, is_empty_string().
pub(crate) fn is_empty_string(str: &[u8]) -> bool {
    strip_empty_characters(str.to_vec(), str.len(), false).is_empty()
}

#[cfg(test)]
mod tests;
