use crate::support::fields::Random;

// The deepest nesting the server's JSON decoding takes, counting the outer
// array (tdutils/td/utils/JsonBuilder.h, json_decode()).
const DEPTH_MAX: usize = 101;

// The byte at which TDLib's cleaning cuts a longer string, before the first
// character that starts there or later
// (td/telegram/misc.cpp, clean_input_string()).
const CUT_BYTES: usize = 34_996;

const SPACES: [&[u8]; 3] = [b" ", b"\n\t", b"\r\n "];

// Offsets and lengths at and past the edges of the `int` the server reads
// them as.
const EDGES: [i64; 6] = [
    2_147_483_647,
    -2_147_483_648,
    1 << 31,
    -(1 << 31) - 1,
    (1 << 32) - 1,
    1 << 40,
];

const VALUES: [&[u8]; 26] = [
    b"null",
    b"1",
    b"\"[]\"",
    b"{\"type\":\"bold\",\"offset\":0,\"length\":1}",
    b"[{\"type\":\"bold\",\"offset\":0,\"length\":1}",
    b"[1,]",
    b"[]]",
    b"[] []",
    b" \t\r\n",
    b"\xff",
    b"[\"a",
    b"[\"a\\",
    b"[\"\\u00\"]",
    b"[\"\\u00zz\"]",
    b"[\"\\ud83d\\u00zz\"]",
    b"\"\\u00\"",
    b"[fals]",
    b"[tru]",
    b"[nul]",
    b"[1,",
    b"[1 2]",
    b"[{",
    b"[{\"type\" \"bold\"}]",
    b"[{\"type\":tru}]",
    b"[{\"type\":\"bold\",",
    b"[{\"type\":\"bold\"",
];

const FLAWED: [&[u8]; 27] = [
    b"1",
    b"null",
    b"[]",
    b"\"bold\"",
    b"true",
    b"{}",
    b"{\"offset\":0,\"length\":1}",
    b"{\"type\":\"bold\",\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":0}",
    b"{\"type\":\"\",\"offset\":0,\"length\":1}",
    b"{\"type\":\"BOLD\",\"offset\":0,\"length\":1}",
    b"{\"type\":\"underlined\",\"offset\":0,\"length\":1}",
    b"{\"type\":1,\"offset\":0,\"length\":1}",
    b"{\"type\":true,\"offset\":0,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":\"x\",\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":\"\xff\",\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":1.5,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":true,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":0,\"length\":null}",
    b"{\"type\":\"bold\",\"offset\":+1,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":01,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":1e0,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":0,\"length\":\" 1\"}",
    b"{\"type\":\"bold\" \"offset\":0,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":0,\"length\":1,}",
    b"{type:\"bold\",\"offset\":0,\"length\":1}",
    b"{\"type\":\"bold\\ud800\",\"offset\":0,\"length\":1}",
];

const LENIENT: [&[u8]; 5] = [
    b"{\"type\":\"bold\",\"offset\":0,\"length\":1,\"type\":\"italic\"}",
    b"{\"type\":\"bo\\ld\",\"offset\":0,\"length\":1}",
    b"{\"type\":\"\\u0062old\",\"offset\":0,\"length\":1}",
    b"{\"\\u0074ype\":\"bold\",\"offset\":0,\"length\":1}",
    b"{\"type\":\"bold\",\"offset\":0,\"length\":1,\"extra\":[{\"a\":[]}]}",
];

const URLS: [&[u8]; 18] = [
    b",\"url\":\"https://example.com/\"",
    b",\"url\":\"http://example.com/a/b?c=d&e=f#g\"",
    b",\"url\":\"HTTPS://EXAMPLE.COM\"",
    b",\"url\":\"example.com\"",
    b",\"url\":\"t.me/username\"",
    b",\"url\":\"tg://user?id=7\"",
    b",\"url\":\"tg://resolve?domain=username\"",
    b",\"url\":\"ton://example\"",
    b",\"url\":\"tonsite://example.ton\"",
    b",\"url\":\"https://\xd0\xbf\xd1\x80\xd0\xb8\xd0\xbc\xd0\xb5\xd1\x80.\xd1\x80\xd1\x84/\"",
    b",\"url\":\"https://\\u043f\\u0440\\u0438\\u043c\\u0435\\u0440.\\u0440\\u0444/\"",
    b",\"url\":\"https://user:pass@example.com:8080/path\"",
    b",\"url\":\"https://exa%41mple.com:080/a b \"",
    b",\"url\":\"http://127.0.0.1/\"",
    b",\"url\":\"http://[::1]/\"",
    b",\"url\":\"https://[2001:db8::1]:443/\"",
    b",\"url\":\"http://[FFFF::1]/\"",
    b",\"url\":\"http://[::ffff:1.2.3.4]/\"",
];

const OTHER_URLS: [&[u8]; 45] = [
    b",\"url\":\"tg://user?id=0\"",
    b",\"url\":\"tg://user?id=987654321\"", // the bot's own ID
    b",\"url\":\"tg://user?id=1099511627776\"",
    b",\"url\":\"tg:user?id=7\"",
    b",\"url\":\"tg://user/?id=7#x\"",
    b",\"url\":\"tg://user/\"",
    b",\"url\":\"tg://user?id=abc\"",
    b",\"url\":\"tg://user?foo=1&id=7\"",
    b",\"url\":\"tg://user?foo=1&bar\"",
    b",\"url\":\"tg://user?\"",
    b",\"url\":\"tg://example:8080\"",
    b",\"url\":\"tg://us@example\"",
    b",\"url\":\"tg:http://example.com\"",
    b",\"url\":\"tg://exa.mple\"",
    b",\"url\":\"ton://[::1]\"",
    b",\"url\":\"tonsite://exa!mple.ton\"",
    b",\"url\":\"https://example.com:0/\"",
    b",\"url\":\"https://example.com:65536/\"",
    b",\"url\":\"http://[]/\"",
    b",\"url\":\"http://[1::2::3]/\"",
    b",\"url\":\"http://[::1%]/\"",
    b",\"url\":\"http://[::1%lo0]/\"",
    b",\"url\":\"http://[::1%\xf0\x9f\x98\x80]/\"",
    b",\"url\":\"http://[::1%%]/\"",
    b",\"url\":\"http://[00001::1]/\"",
    b",\"url\":\"tg://[00001::1]\"",
    b",\"url\":\"http://[10000::1]/\"",
    b",\"url\":\"http://[::01.2.3.4]/\"",
    b",\"url\":\"http://[::1.2.3.04]/\"",
    b",\"url\":\"http://[::1.2.3]/\"",
    b",\"url\":\"http:///path\"",
    b",\"url\":\"http://./\"",
    b",\"url\":\"https://exa%zzmple.com/\"",
    b",\"url\":\"https://exa%4zmple.com/\"",
    b",\"url\":\"https://us%zz@example.com/\"",
    b",\"url\":\"https://us er@example.com/\"",
    b",\"url\":\"ftp://example.com/\"",
    b",\"url\":\"mailto:user@example.com\"",
    b",\"url\":\"not a url\"",
    b",\"url\":\"\"",
    b",\"url\":\"https://a.example/\xff\"",
    b",\"url\":\"https://example.com/\\ud800\\t\"",
    b",\"url\":true",
    b",\"url\":5",
    b"",
];

const USERS: [&[u8]; 4] = [
    b",\"user\":{\"id\":7}",
    b",\"user\":{\"id\":7,\"is_bot\":false,\"first_name\":\"Ann\"}",
    b",\"user\":{\"id\":987654321}", // the bot's own ID
    b",\"user\":{\"id\":1099511627775}",
];

const OTHER_USERS: [&[u8]; 13] = [
    b",\"user\":{\"id\":0}",
    b",\"user\":{\"id\":-7}",
    b",\"user\":{\"id\":\"7\"}",
    b",\"user\":{\"id\":1099511627776}",
    b",\"user\":{\"id\":9223372036854775808}",
    b",\"user\":{\"id\":7.5}",
    b",\"user\":{}",
    b",\"user\":7",
    b",\"user\":null",
    b",\"user\":true",
    b",\"user\":\"7\"",
    b",\"user\":[]",
    b"",
];

const LANGUAGES: [&[u8]; 6] = [
    b"",
    b",\"language\":\"\"",
    b",\"language\":\"rust\"",
    b",\"language\":\"c++\"",
    b",\"language\":\"\xe6\x97\xa5\xe6\x9c\xac\"",
    b",\"language\":\"\\ud83d\\ude00\"",
];

const OTHER_LANGUAGES: [&[u8]; 7] = [
    b",\"language\":\"\xff\"",
    b",\"language\":true",
    b",\"language\":5",
    b",\"language\":\"a\\u0000b\"",
    b",\"language\":\"a\\b\\f\\n\\r\\tb\"",
    b",\"language\":\"\\ud83d\"",
    b",\"language\":\"\\ud83d\\u0041\"",
];

const CUSTOM_EMOJI_IDS: [&[u8]; 3] = [
    b",\"custom_emoji_id\":\"5368324170671202286\"",
    b",\"custom_emoji_id\":5368324170671202286",
    b",\"custom_emoji_id\":\"-1\"",
];

const OTHER_CUSTOM_EMOJI_IDS: [&[u8]; 6] = [
    b",\"custom_emoji_id\":\"0\"",
    b",\"custom_emoji_id\":\"x\"",
    b",\"custom_emoji_id\":\"9223372036854775808\"",
    b",\"custom_emoji_id\":\"18446744073709551615\"",
    b",\"custom_emoji_id\":[]",
    b"",
];

const UNIX_TIMES: [&[u8]; 4] = [
    b",\"unix_time\":1767225600",
    b",\"unix_time\":1",
    b",\"unix_time\":2147483647",
    b",\"unix_time\":\"1767225600\"",
];

const OTHER_UNIX_TIMES: [&[u8]; 5] = [
    b",\"unix_time\":0",
    b",\"unix_time\":-1",
    b",\"unix_time\":2147483648",
    b",\"unix_time\":1.5",
    b"",
];

const DATE_TIME_FORMATS: [&[u8]; 13] = [
    b"",
    b",\"date_time_format\":\"\"",
    b",\"date_time_format\":\"r\"",
    b",\"date_time_format\":\"R\"",
    b",\"date_time_format\":\"wDT\"",
    b",\"date_time_format\":\"d\"",
    b",\"date_time_format\":\"D\"",
    b",\"date_time_format\":\"t\"",
    b",\"date_time_format\":\"T\"",
    b",\"date_time_format\":\"w\"",
    b",\"date_time_format\":\"W\"",
    b",\"date_time_format\":\"tdw\"",
    b",\"date_time_format\":\"TTd\"",
];

const OTHER_DATE_TIME_FORMATS: [&[u8]; 7] = [
    b",\"date_time_format\":\"rr\"",
    b",\"date_time_format\":\"tx\"",
    b",\"date_time_format\":\"x\"",
    b",\"date_time_format\":\"\xc3\xa9\"",
    b",\"date_time_format\":[]",
    b",\"date_time_format\":5",
    b",\"date_time_format\":\"r \"",
];

const TIED_URLS: [&[u8]; 3] = [
    b",\"url\":\"https://a.example/\"",
    b",\"url\":\"https://b.example/\"",
    b",\"url\":\"https://c.example/\"",
];

const TIED_USERS: [&[u8]; 2] = [b",\"user\":{\"id\":7}", b",\"user\":{\"id\":8}"];

const TIED_LANGUAGES: [&[u8]; 3] = [
    b",\"language\":\"rust\"",
    b",\"language\":\"c++\"",
    b",\"language\":\"go\"",
];

const TIED_CUSTOM_EMOJI_IDS: [&[u8]; 3] = [
    b",\"custom_emoji_id\":\"1\"",
    b",\"custom_emoji_id\":\"2\"",
    b",\"custom_emoji_id\":\"3\"",
];

const TIED_UNIX_TIMES: [&[u8]; 3] = [
    b",\"unix_time\":1",
    b",\"unix_time\":2",
    b",\"unix_time\":3",
];

// The kinds the server drops when a bot sends them
// (telegram-bot-api/Client.cpp, Client::get_text_entity_type()).
const FOUND_KINDS: [&[u8]; 9] = [
    b"mention",
    b"hashtag",
    b"cashtag",
    b"bot_command",
    b"url",
    b"email",
    b"phone_number",
    b"bank_card_number",
    b"ton_address",
];

#[derive(Clone, Copy)]
enum Kind {
    Plain(&'static [u8]),
    Pre,
    Link,
    CustomEmoji,
    Quote,
    DateTime,
}

const KINDS: [Kind; 11] = [
    Kind::Plain(b"bold"),
    Kind::Plain(b"italic"),
    Kind::Plain(b"underline"),
    Kind::Plain(b"strikethrough"),
    Kind::Plain(b"spoiler"),
    Kind::Plain(b"code"),
    Kind::Pre,
    Kind::Link,
    Kind::CustomEmoji,
    Kind::Quote,
    Kind::DateTime,
];

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Entities {
    Array {
        members: Vec<Member>,
        space: &'static [u8],
    },
    Value(Vec<u8>),
}

impl Entities {
    pub(crate) fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Value(value) => value.clone(),
            Self::Array { members, space } => {
                let mut bytes = vec![b'['];
                for (index, member) in members.iter().enumerate() {
                    if index > 0 {
                        bytes.push(b',');
                    }
                    bytes.extend_from_slice(space);
                    member.write(&mut bytes, space);
                }
                bytes.extend_from_slice(space);
                bytes.push(b']');
                bytes
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Member {
    Entity {
        kind: &'static [u8],
        offset: i64,
        length: i64,
        quoted: bool,
        fields: Vec<u8>,
    },
    Flawed(&'static [u8]),
}

impl Member {
    fn write(&self, bytes: &mut Vec<u8>, space: &[u8]) {
        match self {
            Self::Flawed(member) => bytes.extend_from_slice(member),
            Self::Entity {
                kind,
                offset,
                length,
                quoted,
                fields,
            } => {
                let number = |value: &i64| {
                    if *quoted {
                        format!("\"{value}\"").into_bytes()
                    } else {
                        value.to_string().into_bytes()
                    }
                };
                let pairs = [
                    (b"type".as_slice(), [b"\"".as_slice(), kind, b"\""].concat()),
                    (b"offset", number(offset)),
                    (b"length", number(length)),
                ];
                bytes.push(b'{');
                for (index, (key, value)) in pairs.into_iter().enumerate() {
                    if index > 0 {
                        bytes.push(b',');
                    }
                    for piece in [space, b"\"", key, b"\"", space, b":", space] {
                        bytes.extend_from_slice(piece);
                    }
                    bytes.extend_from_slice(&value);
                }
                bytes.extend_from_slice(fields);
                bytes.extend_from_slice(space);
                bytes.push(b'}');
            }
        }
    }
}

struct Forms {
    link: (&'static [u8], Vec<u8>),
    quote: &'static [u8],
    language: Vec<u8>,
    custom_emoji_id: &'static [u8],
    date: Vec<u8>,
}

impl Forms {
    fn draw(random: &mut Random, long_strings: bool) -> Self {
        let link = if random.below(4) == 0 {
            (
                b"text_mention".as_slice(),
                pick_mostly(random, &USERS, &OTHER_USERS).to_vec(),
            )
        } else if long_strings && random.below(40) == 0 {
            (
                b"text_link".as_slice(),
                if random.below(2) == 0 {
                    past_cleaning(random, b"url", b"https://example.com/")
                } else {
                    padded_ipv6_group(random)
                },
            )
        } else {
            (
                b"text_link".as_slice(),
                pick_mostly(random, &URLS, &OTHER_URLS).to_vec(),
            )
        };
        let language = if long_strings && random.below(40) == 0 {
            past_cleaning(random, b"language", b"")
        } else {
            pick_mostly(random, &LANGUAGES, &OTHER_LANGUAGES).to_vec()
        };
        Self {
            link,
            quote: random.pick(&[b"blockquote".as_slice(), b"expandable_blockquote"]),
            language,
            custom_emoji_id: pick_mostly(random, &CUSTOM_EMOJI_IDS, &OTHER_CUSTOM_EMOJI_IDS),
            date: [
                pick_mostly(random, &UNIX_TIMES, &OTHER_UNIX_TIMES),
                pick_mostly(random, &DATE_TIME_FORMATS, &OTHER_DATE_TIME_FORMATS),
            ]
            .concat(),
        }
    }

    fn entity(&self, random: &mut Random, kind: Kind, offset: i64, length: i64) -> Member {
        let (kind, fields) = match kind {
            Kind::Plain(kind) => (kind, Vec::new()),
            Kind::Pre => (b"pre".as_slice(), self.language.clone()),
            Kind::Link => (self.link.0, self.link.1.clone()),
            Kind::CustomEmoji => (b"custom_emoji".as_slice(), self.custom_emoji_id.to_vec()),
            Kind::Quote => (self.quote, Vec::new()),
            Kind::DateTime => (b"date_time".as_slice(), self.date.clone()),
        };
        Member::Entity {
            kind,
            offset,
            length,
            quoted: random.below(10) == 0,
            fields,
        }
    }
}

pub(crate) fn draw_entities(seed: u64, fields: &[Vec<u8>]) -> Vec<Entities> {
    // A stream of its own, so a seed's fields stay as `draw_fields` draws them.
    let mut random = Random(!seed);
    fields
        .iter()
        .map(|field| draw(&mut random, field))
        .collect()
}

fn draw(random: &mut Random, field: &[u8]) -> Entities {
    match random.below(20) {
        0..3 => Entities::Value(Vec::new()),
        3 => Entities::Value(draw_value(random)),
        _ => Entities::Array {
            members: draw_members(random, field),
            space: if random.below(10) == 0 {
                random.pick(&SPACES)
            } else {
                b""
            },
        },
    }
}

fn draw_value(random: &mut Random) -> Vec<u8> {
    if random.below(3) == 0 {
        let depth = DEPTH_MAX - 1 + random.below(4);
        return [vec![b'['; depth], vec![b']'; depth]].concat();
    }
    random.pick(&VALUES).to_vec()
}

fn draw_members(random: &mut Random, field: &[u8]) -> Vec<Member> {
    let units = utf16_length(field);
    let layout = random.below(20);
    // A string past cleaning's cut in each of an array laid end to end would
    // take the entities past the cap of the server's HTTP layer.
    let forms = Forms::draw(random, !(1..4).contains(&layout));
    let mut members: Vec<Member> = match layout {
        0 => Vec::new(),
        // Laid end to end, around the 100 entities, custom emoji aside, that the
        // encoding sends at most, two kinds in turn, so no entity merges with
        // the next.
        1..4 => {
            let first = random.below(KINDS.len());
            let second = (first + 1 + random.below(KINDS.len() - 1)) % KINDS.len();
            (0..95 + random.below(16))
                .map(|index| {
                    let kind = KINDS[if index % 2 == 0 { first } else { second }];
                    forms.entity(random, kind, index as i64, 1)
                })
                .collect()
        }
        // Runs of entities the sort ties, on each side of the 16 entities the
        // reference's sort keeps in their order.
        4..6 => {
            let size = if random.below(2) == 0 {
                2 + random.below(15)
            } else {
                17 + random.below(24)
            };
            let mut members = Vec::new();
            let mut offset = 0;
            while members.len() < size {
                let family = random.below(5);
                for _ in 0..1 + random.below(4) {
                    members.push(tied_entity(random, family, offset, 1));
                }
                offset += 1;
            }
            members.truncate(size);
            members
        }
        _ => {
            let count = match random.below(6) {
                0 | 1 => 4 + random.below(9),
                2 => 17 + random.below(24),
                _ => 1 + random.below(3),
            };
            let mut members: Vec<Member> = (0..count)
                .map(|_| {
                    let kind = if random.below(8) == 0 {
                        Kind::Plain(random.pick(&FOUND_KINDS))
                    } else {
                        random.pick(&KINDS)
                    };
                    let (offset, length) = draw_range(random, units);
                    forms.entity(random, kind, offset, length)
                })
                .collect();
            for _ in 0..random.below(4) {
                let index = random.below(members.len());
                if let Member::Entity {
                    kind,
                    offset,
                    length,
                    ..
                } = members[index]
                {
                    let twin = match tie_family(kind) {
                        Some(family) => tied_entity(random, family, offset, length),
                        None => members[index].clone(),
                    };
                    members.push(twin);
                }
            }
            members
        }
    };
    shuffle(random, &mut members);
    if !members.is_empty() && random.below(8) == 0 {
        let index = random.below(members.len());
        members[index] = Member::Flawed(
            if random.below(FLAWED.len() + LENIENT.len()) < LENIENT.len() {
                random.pick(&LENIENT)
            } else {
                random.pick(&FLAWED)
            },
        );
    }
    members
}

fn tied_entity(random: &mut Random, family: usize, offset: i64, length: i64) -> Member {
    let (kind, fields) = match family {
        0 if random.below(4) == 0 => (b"text_mention".as_slice(), random.pick(&TIED_USERS)),
        0 => (b"text_link".as_slice(), random.pick(&TIED_URLS)),
        1 => (
            random.pick(&[b"blockquote".as_slice(), b"expandable_blockquote"]),
            b"".as_slice(),
        ),
        2 => (b"pre".as_slice(), random.pick(&TIED_LANGUAGES)),
        3 => (
            b"custom_emoji".as_slice(),
            random.pick(&TIED_CUSTOM_EMOJI_IDS),
        ),
        _ => (b"date_time".as_slice(), random.pick(&TIED_UNIX_TIMES)),
    };
    Member::Entity {
        kind,
        offset,
        length,
        quoted: false,
        fields: fields.to_vec(),
    }
}

fn tie_family(kind: &[u8]) -> Option<usize> {
    match kind {
        b"text_link" | b"text_mention" => Some(0),
        b"blockquote" | b"expandable_blockquote" => Some(1),
        b"pre" => Some(2),
        b"custom_emoji" => Some(3),
        b"date_time" => Some(4),
        _ => None,
    }
}

fn draw_range(random: &mut Random, units: i64) -> (i64, i64) {
    let offset = match random.below(40) {
        0 => units + 1,
        1 => -1,
        2 => random.pick(&EDGES),
        _ => random.below(units as usize + 1) as i64,
    };
    let rest = (units - offset).max(0);
    let length = match random.below(40) {
        0 => rest + 1,
        1 => -1,
        2 => random.pick(&EDGES),
        3..6 => 0,
        6..22 => 1 + random.below(rest.clamp(1, 8) as usize) as i64,
        _ => random.below(rest as usize + 1) as i64,
    };
    (offset, length)
}

fn past_cleaning(random: &mut Random, key: &[u8], prefix: &[u8]) -> Vec<u8> {
    let ascii = CUT_BYTES - prefix.len() - random.below(16);
    [
        b",\"".as_slice(),
        key,
        b"\":\"",
        prefix,
        &vec![b'a'; ascii],
        "\u{e9}".repeat(8).as_bytes(),
        b"\"",
    ]
    .concat()
}

fn padded_ipv6_group(random: &mut Random) -> Vec<u8> {
    let zeros = random.below(CUT_BYTES - 32); // short of cleaning's cut
    [
        b",\"url\":\"http://[".as_slice(),
        &vec![b'0'; zeros],
        b"1::1]/\"",
    ]
    .concat()
}

fn utf16_length(field: &[u8]) -> i64 {
    String::from_utf8_lossy(field).encode_utf16().count() as i64
}

fn pick_mostly<T: Copy>(random: &mut Random, valid: &[T], others: &[T]) -> T {
    if random.below(4) == 0 {
        random.pick(others)
    } else {
        random.pick(valid)
    }
}

fn shuffle<T>(random: &mut Random, items: &mut [T]) {
    for index in (1..items.len()).rev() {
        items.swap(index, random.below(index + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::support::fields::draw_fields;

    fn drawn() -> Vec<Entities> {
        draw_entities(1, &draw_fields(1, 10_000))
    }

    fn members(drawn: &[Entities]) -> impl Iterator<Item = &Member> {
        drawn.iter().flat_map(|entities| match entities {
            Entities::Array { members, .. } => members.as_slice(),
            Entities::Value(_) => &[],
        })
    }

    #[test]
    fn a_seed_draws_the_same_entities_each_time() {
        let fields = draw_fields(7, 300);
        assert_eq!(draw_entities(7, &fields), draw_entities(7, &fields));
    }

    #[test]
    fn the_entities_of_a_seed_hold_each_listed_form() {
        let drawn = drawn();
        let mut entities = Vec::new();
        let mut flawed = Vec::new();
        for member in members(&drawn) {
            match member {
                Member::Entity { kind, fields, .. } => entities.push((*kind, fields.as_slice())),
                Member::Flawed(member) => flawed.push(*member),
            }
        }
        let kinds: Vec<&[u8]> = entities.iter().map(|&(kind, _)| kind).collect();

        for (kind, forms) in [
            (
                b"text_link".as_slice(),
                [URLS.as_slice(), &OTHER_URLS].concat(),
            ),
            (b"text_mention", [USERS.as_slice(), &OTHER_USERS].concat()),
            (b"pre", [LANGUAGES.as_slice(), &OTHER_LANGUAGES].concat()),
            (
                b"custom_emoji",
                [CUSTOM_EMOJI_IDS.as_slice(), &OTHER_CUSTOM_EMOJI_IDS].concat(),
            ),
        ] {
            for form in forms {
                assert!(
                    entities.contains(&(kind, form)),
                    "{} {}",
                    kind.escape_ascii(),
                    form.escape_ascii()
                );
            }
        }
        // A date's fields are its Unix time's form, then its format's.
        let dates: Vec<&[u8]> = entities
            .iter()
            .filter(|&&(kind, _)| kind == b"date_time")
            .map(|&(_, fields)| fields)
            .collect();
        let unix_times = [UNIX_TIMES.as_slice(), &OTHER_UNIX_TIMES].concat();
        let formats = [DATE_TIME_FORMATS.as_slice(), &OTHER_DATE_TIME_FORMATS].concat();
        for unix_time in &unix_times {
            assert!(
                dates.iter().any(|date| date
                    .strip_prefix(*unix_time)
                    .is_some_and(|format| formats.contains(&format))),
                "{}",
                unix_time.escape_ascii()
            );
        }
        for format in &formats {
            assert!(
                dates.iter().any(|date| date
                    .strip_suffix(*format)
                    .is_some_and(|unix_time| unix_times.contains(&unix_time))),
                "{}",
                format.escape_ascii()
            );
        }
        let bot_kinds = [
            b"bold".as_slice(),
            b"italic",
            b"underline",
            b"strikethrough",
            b"spoiler",
            b"code",
            b"pre",
            b"text_link",
            b"text_mention",
            b"custom_emoji",
            b"blockquote",
            b"expandable_blockquote",
            b"date_time",
        ];
        for kind in bot_kinds.iter().chain(&FOUND_KINDS) {
            assert!(kinds.contains(kind), "{}", kind.escape_ascii());
        }
        for member in FLAWED.into_iter().chain(LENIENT) {
            assert!(flawed.contains(&member), "{}", member.escape_ascii());
        }
        for value in VALUES {
            assert!(
                drawn.contains(&Entities::Value(value.to_vec())),
                "{}",
                value.escape_ascii()
            );
        }
        for space in SPACES {
            assert!(
                drawn.iter().any(|entities| matches!(
                    entities,
                    Entities::Array { space: drawn, .. } if *drawn == space
                )),
                "{}",
                space.escape_ascii()
            );
        }
    }

    #[test]
    fn the_entities_of_a_seed_reach_each_count_and_depth_the_path_checks() {
        let drawn = drawn();
        let counts: Vec<usize> = drawn
            .iter()
            .filter_map(|entities| match entities {
                Entities::Array { members, .. } => Some(members.len()),
                Entities::Value(_) => None,
            })
            .collect();
        let past_cleaning = |drawn_kind: &[u8]| {
            members(&drawn).any(|member| {
                matches!(member, Member::Entity { kind, fields, .. }
                    if *kind == drawn_kind && fields.len() > CUT_BYTES)
            })
        };
        let nested = |depth: usize| {
            drawn.contains(&Entities::Value(
                [vec![b'['; depth], vec![b']'; depth]].concat(),
            ))
        };

        for (case, found) in [
            ("no entities", drawn.contains(&Entities::Value(Vec::new()))),
            ("an empty array", counts.contains(&0)),
            ("the 100 entities the encoding sends", counts.contains(&100)),
            ("one entity past them", counts.contains(&101)),
            ("arrays nested to the depth limit", nested(DEPTH_MAX)),
            ("arrays nested one past it", nested(DEPTH_MAX + 1)),
            (
                "a URL past what cleaning keeps",
                past_cleaning(b"text_link"),
            ),
            ("a language past it", past_cleaning(b"pre")),
            (
                "an IPv6 host's hex group padded to thousands of digits",
                members(&drawn).any(|member| {
                    matches!(member, Member::Entity { fields, .. }
                        if fields.starts_with(b",\"url\":\"http://[0") && fields.len() > 1_000)
                }),
            ),
        ] {
            assert!(found, "{case}");
        }
    }

    #[test]
    fn the_entities_of_a_seed_reach_each_edge_of_a_range() {
        let drawn = drawn();
        let ranges: Vec<(i64, i64)> = members(&drawn)
            .filter_map(|member| match member {
                Member::Entity { offset, length, .. } => Some((*offset, *length)),
                Member::Flawed(_) => None,
            })
            .collect();

        for edge in EDGES.into_iter().chain([-1, 0]) {
            assert!(
                ranges.iter().any(|&(offset, _)| offset == edge),
                "offset {edge}"
            );
            assert!(
                ranges.iter().any(|&(_, length)| length == edge),
                "length {edge}"
            );
        }
    }

    #[test]
    fn no_request_sends_entities_past_the_cap_of_the_servers_http_layer() {
        // No verdict covers a request whose parameters pass it
        // (tdnet/td/net/HttpReader.h, HttpReader::MAX_TOTAL_PARAMETERS_LENGTH).
        let largest = drawn().iter().map(|entities| entities.bytes().len()).max();

        assert!(
            largest.is_some_and(|largest| largest <= 1 << 20),
            "{largest:?}"
        );
    }

    #[test]
    fn the_entities_of_a_seed_tie_yet_differ_in_arrays_of_up_to_16_and_past_it() {
        let family = |kind: &[u8], fields: &[u8]| match kind {
            b"text_link" if TIED_URLS.contains(&fields) => Some(0),
            b"text_mention" if TIED_USERS.contains(&fields) => Some(0),
            b"blockquote" | b"expandable_blockquote" => Some(1),
            b"pre" if TIED_LANGUAGES.contains(&fields) => Some(2),
            b"custom_emoji" if TIED_CUSTOM_EMOJI_IDS.contains(&fields) => Some(3),
            b"date_time" if TIED_UNIX_TIMES.contains(&fields) => Some(4),
            _ => None,
        };
        let mut found = [false; 2];

        for entities in drawn() {
            let Entities::Array { members, .. } = entities else {
                continue;
            };
            let tied: Vec<_> = members
                .iter()
                .filter_map(|member| match member {
                    Member::Entity {
                        kind,
                        offset,
                        length,
                        fields,
                        ..
                    } => Some((
                        family(kind, fields)?,
                        *offset,
                        *length,
                        *kind,
                        fields.as_slice(),
                    )),
                    Member::Flawed(_) => None,
                })
                .collect();
            let tie_yet_differ = tied.iter().enumerate().any(|(index, a)| {
                tied[index + 1..]
                    .iter()
                    .any(|b| (a.0, a.1, a.2) == (b.0, b.1, b.2) && (a.3, a.4) != (b.3, b.4))
            });
            if tie_yet_differ {
                found[usize::from(members.len() > 16)] = true;
            }
        }

        assert_eq!(found, [true, true]);
    }

    #[test]
    fn an_array_writes_its_members_with_its_space() {
        let entities = Entities::Array {
            members: vec![
                Member::Entity {
                    kind: b"pre",
                    offset: 1,
                    length: 2,
                    quoted: true,
                    fields: b",\"language\":\"rust\"".to_vec(),
                },
                Member::Flawed(b"null"),
            ],
            space: b" ",
        };

        assert_eq!(
            entities.bytes(),
            b"[ { \"type\" : \"pre\", \"offset\" : \"1\", \"length\" : \"2\",\
              \"language\":\"rust\" }, null ]"
        );
    }
}
