// The server's cap
// (telegram-bot-api/Client.cpp, Client::get_formatted_text()).
pub(crate) const TEXT_BYTES_MAX: usize = 1 << 15;

// TDLib's limit
// (td/telegram/MessageContent.cpp, create_input_message_content()).
pub(crate) const TEXT_CODE_POINTS_MAX: usize = 4096;

// TDLib's limit on a media's caption
// (td/telegram/MessageContent.cpp, get_input_message_content()).
pub(crate) const CAPTION_CODE_POINTS_MAX: usize = 1024;

// Characters TDLib's cleaning drops
// (td/telegram/misc.cpp, clean_input_string()).
const DROPPED: [&str; 10] = [
    "\u{2028}", "\u{2029}", "\u{202a}", "\u{202b}", "\u{202c}", "\u{202d}", "\u{202e}", "\u{333}",
    "\u{33f}", "\u{30a}",
];

// Characters a text of nothing else counts as empty
// (td/telegram/misc.cpp, strip_empty_characters()).
const EMPTY: [&str; 23] = [
    "\u{1680}", "\u{180e}", "\u{2000}", "\u{2001}", "\u{2002}", "\u{2003}", "\u{2004}", "\u{2005}",
    "\u{2006}", "\u{2007}", "\u{2008}", "\u{2009}", "\u{200a}", "\u{202f}", "\u{205f}", "\u{2800}",
    "\u{3000}", "\u{fffc}", "\u{200b}", "\u{200c}", "\u{200d}", "\u{feff}", "\u{a0}",
];

// Characters next to those that cleaning and the test of emptiness look for,
// so each byte comparison also fails, and those at the edges of UTF-8's
// lengths and of the surrogates.
const NEAR: [&str; 29] = [
    "\u{2027}",
    "\u{2010}",
    "\u{205e}",
    "\u{2060}",
    "\u{20ac}",
    "\u{332}",
    "\u{334}",
    "\u{33e}",
    "\u{300}",
    "\u{309}",
    "\u{30b}",
    "\u{1681}",
    "\u{180f}",
    "\u{3001}",
    "\u{fffd}",
    "\u{fefe}",
    "\u{a1}",
    "\u{9f}",
    "\u{e0080}",
    "\u{e1000}",
    "\u{f0000}",
    "\u{80}",
    "\u{7ff}",
    "\u{800}",
    "\u{d7ff}",
    "\u{e000}",
    "\u{ffff}",
    "\u{10000}",
    "\u{10ffff}",
];

// Text that TDLib finds entities in, between spaces that keep it apart from
// the pieces beside it (td/telegram/MessageEntity.cpp, find_entities()).
const FOUND: [&str; 15] = [
    " @username ",
    " @a_bot ",
    " #hashtag ",
    " #\u{442}\u{435}\u{433} ",
    " $USD ",
    " /start ",
    " /start@a_bot ",
    " https://example.com/a?b=c ",
    " example.org ",
    " t.me/username ",
    " www.example.com/path ",
    " user@example.com ",
    " EQAAAQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHx2j ",
    " tg://resolve?domain=username ",
    " 4242 4242 4242 4242 ",
];

// Bytes that are no UTF-8, a row for each test of TDLib's check that they
// fail (tdutils/td/utils/utf8.cpp, check_utf8()).
#[rustfmt::skip]
const INVALID: [&[u8]; 19] = [
    b"\x80", b"\xbf",                                              // a continuation byte first
    b"\xc3", b"\xe2\x80", b"\xf0\x9f\x98",                         // a character cut short
    b"\xc0\x80", b"\xc1\xbf",                                      // too long a form, in two bytes
    b"\xe0\x80\x80", b"\xe0\x9f\xbf",                              // too long a form, in three
    b"\xf0\x80\x80\x80", b"\xf0\x8f\xbf\xbf",                      // too long a form, in four
    b"\xed\xa0\x80", b"\xed\xbf\xbf",                              // a surrogate
    b"\xf4\x90\x80\x80", b"\xf5\x80\x80\x80", b"\xf7\xbf\xbf\xbf", // past U+10FFFF
    b"\xf8", b"\xfe", b"\xff",                                     // no character's first byte
];

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Class {
    Ascii,
    Blank,
    Control,
    Dropped,
    // Runs that cleaning rewrites
    // (td/telegram/misc.cpp, replace_offending_characters()).
    Marks,
    Empty,
    Near,
    Other,
    Found,
    Invalid,
}

const CLASSES: [Class; 10] = [
    Class::Ascii,
    Class::Blank,
    Class::Control,
    Class::Dropped,
    Class::Marks,
    Class::Empty,
    Class::Near,
    Class::Other,
    Class::Found,
    Class::Invalid,
];

// SplitMix64, so a seed draws the same fields on every platform and with every
// Rust release.
pub(crate) struct Random(pub(crate) u64);

impl Random {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub(crate) fn below(&mut self, bound: usize) -> usize {
        // The remainder favors the low numbers by far less than a draw of
        // fields can show.
        (self.next_u64() % bound as u64) as usize
    }

    pub(crate) fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

pub(crate) fn draw_fields(seed: u64, count: usize) -> Vec<Vec<u8>> {
    let mut random = Random(seed);
    (0..count).map(|_| draw_field(&mut random)).collect()
}

fn draw_field(random: &mut Random) -> Vec<u8> {
    let palette = draw_palette(random);
    let mut field = Vec::new();
    match random.below(1000) {
        0..10 => {}
        10..110 => {
            let limit = random.pick(&[TEXT_CODE_POINTS_MAX, CAPTION_CODE_POINTS_MAX]);
            let target = limit - 2 + random.below(5);
            let mut code_points = 0;
            while code_points < target {
                let piece = draw_piece(random, &palette);
                code_points += count_code_points(&piece);
                field.extend_from_slice(&piece);
            }
        }
        110..140 => {
            let target = TEXT_BYTES_MAX - 2 + random.below(5);
            while field.len() < target {
                field.extend_from_slice(&draw_piece(random, &palette));
            }
            if random.below(2) == 0 {
                field.truncate(target);
            }
        }
        140..145 => {
            while field.len() < 4 * TEXT_BYTES_MAX {
                field.extend_from_slice(&draw_piece(random, &palette));
            }
        }
        _ => {
            let most = random.pick(&[1, 2, 3, 5, 8, 16, 40, 100]);
            for _ in 0..=random.below(most) {
                field.extend_from_slice(&draw_piece(random, &palette));
            }
        }
    }
    field
}

pub(crate) fn draw_palette(random: &mut Random) -> Vec<Class> {
    let mut palette: Vec<Class> = (0..=random.below(4))
        .map(|_| random.pick(&CLASSES))
        .collect();
    // TDLib refuses a text that is no UTF-8 before any other step, so most
    // fields hold none.
    if random.below(10) < 7 {
        palette.retain(|&class| class != Class::Invalid);
    }
    if palette.is_empty() {
        palette.push(Class::Ascii);
    }
    palette
}

pub(crate) fn draw_piece(random: &mut Random, palette: &[Class]) -> Vec<u8> {
    match random.pick(palette) {
        Class::Ascii => vec![0x21 + random.below(0x5f) as u8],
        Class::Blank => vec![random.pick(b" \n")],
        Class::Control => {
            let byte = random.below(0x1f) as u8;
            vec![if byte < b'\n' { byte } else { byte + 1 }]
        }
        Class::Dropped => random.pick(&DROPPED).as_bytes().to_vec(),
        Class::Marks => (0..=random.below(4))
            .flat_map(|_| random.pick(&["\u{200e}", "\u{200f}"]).bytes())
            .collect(),
        Class::Empty => {
            if random.below(4) == 0 {
                encode(0xe0000 + random.below(0x80) as u32)
            } else {
                random.pick(&EMPTY).as_bytes().to_vec()
            }
        }
        Class::Near => random.pick(&NEAR).as_bytes().to_vec(),
        Class::Found => random.pick(&FOUND).as_bytes().to_vec(),
        Class::Other => {
            let code_point = match random.below(3) {
                0 => 0x80 + random.below(0x780),
                1 => 0x800 + random.below(0xf800),
                _ => 0x10000 + random.below(0x10_0000),
            };
            encode(code_point as u32)
        }
        Class::Invalid => random.pick(&INVALID).to_vec(),
    }
}

fn encode(code_point: u32) -> Vec<u8> {
    char::from_u32(code_point)
        .unwrap_or(char::REPLACEMENT_CHARACTER)
        .to_string()
        .into_bytes()
}

// Counts as TDLib does (tdutils/td/utils/utf8.h, utf8_length()).
pub(crate) fn count_code_points(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&byte| byte & 0xc0 != 0x80).count()
}

pub(crate) fn without_each_piece<T: Clone>(items: &[T], pieces: usize) -> Vec<Vec<T>> {
    let bound = |piece: usize| piece * items.len() / pieces;
    (0..pieces)
        .map(|piece| [&items[..bound(piece)], &items[bound(piece + 1)..]].concat())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::mem;
    use std::path::Path;

    use crate::support::reference::CHECKOUT;

    fn holds(field: &[u8], piece: &[u8]) -> bool {
        field.windows(piece.len()).any(|window| window == piece)
    }

    fn invalid_runs(field: &[u8]) -> Vec<Vec<u8>> {
        let mut runs = Vec::new();
        let mut run = Vec::new();
        for chunk in field.utf8_chunks() {
            if !chunk.valid().is_empty() && !run.is_empty() {
                runs.push(mem::take(&mut run));
            }
            run.extend_from_slice(chunk.invalid());
        }
        if !run.is_empty() {
            runs.push(run);
        }
        runs
    }

    #[test]
    fn random_gives_splitmix64s_output_for_its_seed() {
        let mut random = Random(0);

        let outputs = [random.next_u64(), random.next_u64(), random.next_u64()];

        assert_eq!(
            outputs,
            [
                0xe220_a839_7b1d_cdaf,
                0x6e78_9e6a_a1b9_65f4,
                0x06c4_5d18_8009_454f
            ]
        );
    }

    #[test]
    fn a_seed_draws_the_same_fields_each_time() {
        assert_eq!(draw_fields(7, 300), draw_fields(7, 300));
    }

    #[test]
    fn the_fields_of_a_seed_reach_each_length_the_path_checks() {
        let fields = draw_fields(1, 2000);

        for (case, found) in [
            ("an empty field", fields.iter().any(Vec::is_empty)),
            (
                "a field at the server's cap",
                fields.iter().any(|field| field.len() == TEXT_BYTES_MAX),
            ),
            (
                "a field one byte past it",
                fields.iter().any(|field| field.len() == TEXT_BYTES_MAX + 1),
            ),
            (
                "a field far past it",
                fields.iter().any(|field| field.len() >= 4 * TEXT_BYTES_MAX),
            ),
            (
                "a field at TDLib's limit",
                fields
                    .iter()
                    .any(|field| count_code_points(field) == TEXT_CODE_POINTS_MAX),
            ),
            (
                "a field one code point past it",
                fields
                    .iter()
                    .any(|field| count_code_points(field) == TEXT_CODE_POINTS_MAX + 1),
            ),
            (
                "a field at TDLib's limit on a caption",
                fields
                    .iter()
                    .any(|field| count_code_points(field) == CAPTION_CODE_POINTS_MAX),
            ),
            (
                "a field one code point past a caption's limit",
                fields
                    .iter()
                    .any(|field| count_code_points(field) == CAPTION_CODE_POINTS_MAX + 1),
            ),
        ] {
            assert!(found, "{case}");
        }
    }

    #[test]
    fn the_fields_of_a_seed_hold_each_listed_piece() {
        let fields = draw_fields(1, 2000);

        for character in DROPPED.iter().chain(&EMPTY).chain(&NEAR).chain(&FOUND) {
            assert!(
                fields
                    .iter()
                    .any(|field| holds(field, character.as_bytes())),
                "{character:?}"
            );
        }
        // A row's bytes can sit inside a valid character, so only invalid runs
        // count.
        for bytes in INVALID {
            assert!(
                fields
                    .iter()
                    .flat_map(|field| invalid_runs(field))
                    .any(|run| holds(&run, bytes)),
                "{}",
                bytes.escape_ascii()
            );
        }
    }

    #[test]
    fn each_space_character_of_the_pinned_source_is_drawn() {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join(CHECKOUT);
        if !checkout.join(".git").exists() {
            eprintln!(
                "the drawn spaces go unchecked: '{}' holds no checkout",
                checkout.display()
            );
            return;
        }
        let path = checkout.join("td/td/telegram/misc.cpp");
        let source =
            fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        let start = source
            .find("space_characters[] = {")
            .expect("strip_empty_characters() declares space_characters");
        let initializer = &source[start..];
        let initializer = &initializer[..initializer.find("};").expect("the initializer closes")];

        for literal in initializer.split("u8\"").skip(1) {
            let escape = literal.split('"').next().unwrap_or_default();
            let space = escape
                .strip_prefix("\\u")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(char::from_u32)
                .unwrap_or_else(|| panic!("a literal that is no \\u escape: {escape}"))
                .to_string();
            assert!(
                EMPTY.contains(&space.as_str()) || DROPPED.contains(&space.as_str()),
                "{space:?}"
            );
        }
    }

    #[test]
    fn without_each_piece_leaves_out_each_part_in_turn() {
        for (case, field, pieces, expected) in [
            (
                "halves",
                b"abcd".as_slice(),
                2,
                vec![b"cd".to_vec(), b"ab".to_vec()],
            ),
            (
                "single bytes",
                b"abc",
                3,
                vec![b"bc".to_vec(), b"ac".to_vec(), b"ab".to_vec()],
            ),
            (
                "uneven parts",
                b"abcde",
                2,
                vec![b"cde".to_vec(), b"ab".to_vec()],
            ),
        ] {
            assert_eq!(without_each_piece(field, pieces), expected, "{case}");
        }
    }
}
