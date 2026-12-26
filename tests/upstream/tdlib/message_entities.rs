// Ported from test/message_entities.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::{Recorder, sort};
use crate::tdlib::custom_emoji_id::CustomEmojiId;
use crate::tdlib::formatted_date::FormattedDate;
use crate::tdlib::message_entity::{
    MessageEntity, Type, fix_formatted_text, parse_html, parse_markdown_v2,
};
use crate::tdlib::user_id::UserId;
use crate::tdutils::utf8::{utf8_utf16_length, utf8_utf16_substr};

fn entity(r#type: Type, offset: i32, length: i32) -> MessageEntity {
    MessageEntity::new(r#type, offset, length, Vec::new())
}

fn entity_type(number: i32) -> Type {
    const TYPES: [Type; 24] = [
        Type::Mention,
        Type::Hashtag,
        Type::BotCommand,
        Type::Url,
        Type::EmailAddress,
        Type::Bold,
        Type::Italic,
        Type::Code,
        Type::Pre,
        Type::PreCode,
        Type::TextUrl,
        Type::MentionName,
        Type::Cashtag,
        Type::PhoneNumber,
        Type::Underline,
        Type::Strikethrough,
        Type::BlockQuote,
        Type::BankCardNumber,
        Type::MediaTimestamp,
        Type::Spoiler,
        Type::CustomEmoji,
        Type::ExpandableBlockQuote,
        Type::FormattedDate,
        Type::TonAddress,
    ];
    TYPES[usize::try_from(number).expect("a type's number")]
}

// Stands in for td::Random's fast() and fast_bool()
// (tdutils/td/utils/Random.cpp, Random::fast_uint32()), from a fixed seed, so
// a failure repeats.
struct Random {
    state: u64,
}

impl Random {
    fn fast_uint32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        u32::try_from((z ^ (z >> 31)) >> 32).expect("the high half of 64 bits")
    }

    fn fast(&mut self, min_value: i32, max_value: i32) -> i32 {
        let range = u32::try_from(max_value - min_value + 1).expect("a range of values");
        min_value + i32::try_from(self.fast_uint32() % range).expect("a value in the range")
    }

    fn fast_bool(&mut self) -> bool {
        (self.fast_uint32() & 1) != 0
    }
}

// Ported from test/message_entities.cpp,
// check_fix_formatted_text(td::string str,
//     td::vector<td::MessageEntity> entities, const td::string &expected_str).
#[expect(
    clippy::too_many_arguments,
    reason = "upstream's helper takes each flag it passes on"
)]
fn check_fix_formatted_text(
    str: &[u8],
    entities: &[MessageEntity],
    expected_str: &[u8],
    expected_entities: &[MessageEntity],
    allow_empty: bool,
    skip_new_entities: bool,
    skip_bot_commands: bool,
    skip_trim: bool,
) {
    let mut fixed_str = str.to_vec();
    let mut fixed_entities = entities.to_vec();
    let result = fix_formatted_text(
        &mut fixed_str,
        &mut fixed_entities,
        allow_empty,
        false,
        skip_new_entities,
        skip_bot_commands,
        true,
        skip_trim,
        None,
        &mut Recorder::default(),
    );
    assert!(result.is_ok(), "{str:02x?} {entities:?}: {result:?}");
    assert_eq!(expected_str, fixed_str, "{str:02x?} {entities:?}");
    assert_eq!(expected_entities, fixed_entities, "{str:02x?} {entities:?}");
}

// Ported from test/message_entities.cpp,
// check_fix_formatted_text(td::string str,
//     td::vector<td::MessageEntity> entities, bool allow_empty).
fn check_fix_formatted_text_fails(
    str: &[u8],
    entities: &[MessageEntity],
    allow_empty: bool,
    skip_new_entities: bool,
    skip_bot_commands: bool,
    skip_trim: bool,
) {
    let mut fixed_str = str.to_vec();
    let mut fixed_entities = entities.to_vec();
    let result = fix_formatted_text(
        &mut fixed_str,
        &mut fixed_entities,
        allow_empty,
        false,
        skip_new_entities,
        skip_bot_commands,
        true,
        skip_trim,
        None,
        &mut Recorder::default(),
    );
    assert!(result.is_err(), "{str:02x?} {entities:?}");
}

// Ported from test/message_entities.cpp,
// TEST(MessageEntities, fix_formatted_text).
#[test]
fn message_entities_fix_formatted_text() {
    let mut str: Vec<u8> = Vec::new();
    let mut fixed_str: Vec<u8> = Vec::new();
    for i in 0..=32_u8 {
        str.push(i);
        if i != 13 {
            if i != 10 {
                fixed_str.push(b' ');
            } else {
                fixed_str.push(*str.last().expect("the byte just pushed"));
            }
        }
    }

    check_fix_formatted_text(&str, &[], b"", &[], true, true, true, true);
    check_fix_formatted_text(&str, &[], b"", &[], true, true, false, true);
    check_fix_formatted_text(&str, &[], b"", &[], true, false, true, true);
    check_fix_formatted_text(&str, &[], b"", &[], true, false, false, true);
    check_fix_formatted_text(&str, &[], b"", &[], true, false, false, false);
    check_fix_formatted_text_fails(&str, &[], false, false, false, false);
    check_fix_formatted_text_fails(&str, &[], false, false, false, true);

    check_fix_formatted_text(b"  aba\n ", &[], b"  aba\n ", &[], true, true, true, true);
    check_fix_formatted_text(b"  aba\n ", &[], b"aba", &[], true, true, true, false);
    check_fix_formatted_text(b"  \n ", &[], b"", &[], true, true, true, true);
    check_fix_formatted_text(b"  \n ", &[], b"", &[], true, true, true, false);
    check_fix_formatted_text_fails(b"  \n ", &[], false, true, true, false);

    str.extend_from_slice(b"a  \r\n  ");
    fixed_str.extend_from_slice(b"a  \n  ");

    for i in 33..=35 {
        let entities = vec![entity(Type::Pre, 0, i)];

        let mut fixed_entities = entities.clone();
        fixed_entities.last_mut().expect("an entity").length = i - 1;
        check_fix_formatted_text(
            &str,
            &entities,
            &fixed_str,
            &fixed_entities,
            true,
            false,
            false,
            true,
        );

        let expected_str = &fixed_str[..33];
        fixed_entities.last_mut().expect("an entity").length = if i == 33 { 32 } else { 33 };
        check_fix_formatted_text(
            &str,
            &entities,
            expected_str,
            &fixed_entities,
            false,
            false,
            false,
            false,
        );
    }

    for i in 33..=35 {
        let entities = vec![entity(Type::Bold, 0, i)];

        let mut fixed_entities = vec![entity(Type::Bold, 0, i - 1)]; // the \r is deleted
        check_fix_formatted_text(
            &str,
            &entities,
            &fixed_str,
            &fixed_entities,
            true,
            false,
            false,
            true,
        );

        let expected_str = &fixed_str[..33];
        if i != 33 {
            fixed_entities.last_mut().expect("an entity").length = 33;
        }
        check_fix_formatted_text(
            &str,
            &entities,
            expected_str,
            &fixed_entities,
            false,
            false,
            false,
            false,
        );
    }

    let str = "\u{1f449} \u{1f449}  ".as_bytes();
    for i in 0..10 {
        let entities = vec![entity(Type::Bold, i, 1)];
        if i != 2 && i != 5 && i != 6 {
            check_fix_formatted_text_fails(str, &entities, true, true, true, true);
            check_fix_formatted_text_fails(str, &entities, false, false, false, false);
        } else {
            check_fix_formatted_text(
                str,
                &entities,
                str,
                &[entity(Type::Bold, i, 1)],
                true,
                true,
                true,
                true,
            );
            if i == 2 {
                check_fix_formatted_text(
                    str,
                    &entities,
                    &str[..str.len() - 2],
                    &[entity(Type::Bold, i, 1)],
                    false,
                    false,
                    false,
                    false,
                );
            } else {
                check_fix_formatted_text(
                    str,
                    &entities,
                    &str[..str.len() - 2],
                    &[],
                    false,
                    false,
                    false,
                    false,
                );
            }
        }
    }

    let str: &[u8] = b"  /test @abaca #ORD $ABC  telegram.org ";
    for skip_trim in [false, true] {
        let expected_str = if skip_trim {
            str
        } else {
            &str[2..str.len() - 1]
        };

        // Upstream also takes skip_new_entities false here, and expects the bot
        // command, the mention, the hashtag, the cashtag, and the URL that
        // find_entities() finds, which the port leaves out.
        let skip_new_entities = true;
        for skip_bot_commands in [false, true] {
            check_fix_formatted_text(
                str,
                &[],
                expected_str,
                &[],
                true,
                skip_new_entities,
                skip_bot_commands,
                skip_trim,
            );
            check_fix_formatted_text(
                str,
                &[],
                expected_str,
                &[],
                false,
                skip_new_entities,
                skip_bot_commands,
                skip_trim,
            );
        }
    }

    let str: &[u8] = b"aba \r\n caba ";
    let size = i32::try_from(str.len()).expect("a short text");
    let user_id = UserId::new(1);
    for length in 1..=3 {
        for offset in 0..=size - length {
            for r#type in [Type::Bold, Type::Url, Type::TextUrl, Type::MentionName] {
                for skip_trim in [false, true] {
                    let fixed_str: &[u8] = if skip_trim {
                        b"aba \n caba "
                    } else {
                        b"aba \n caba"
                    };
                    let fixed_size = i32::try_from(fixed_str.len()).expect("a short text");
                    let mut fixed_length = if offset <= 4 && offset + length >= 5 {
                        length - 1
                    } else {
                        length
                    };
                    let fixed_offset = if offset >= 5 { offset - 1 } else { offset };
                    while fixed_offset + fixed_length > fixed_size {
                        fixed_length -= 1;
                    }

                    let mut entities = vec![entity(r#type, offset, length)];
                    if r#type == Type::TextUrl {
                        entities.last_mut().expect("an entity").argument = b"t.me".to_vec();
                    } else if r#type == Type::MentionName {
                        entities.last_mut().expect("an entity").user_id = user_id;
                    }
                    let mut fixed_entities = Vec::new();
                    if fixed_length > 0 {
                        fixed_entities.push(entity(r#type, fixed_offset, fixed_length));
                        if r#type == Type::TextUrl {
                            fixed_entities.last_mut().expect("an entity").argument =
                                b"t.me".to_vec();
                        } else if r#type == Type::MentionName {
                            fixed_entities.last_mut().expect("an entity").user_id = user_id;
                        }
                    }
                    check_fix_formatted_text(
                        str,
                        &entities,
                        fixed_str,
                        &fixed_entities,
                        true,
                        false,
                        false,
                        skip_trim,
                    );
                }
            }
        }
    }

    let str: &[u8] = b"aba caba";
    let size = i32::try_from(str.len()).expect("a short text");
    for length in -10..=10 {
        for offset in -10..=10 {
            let entities = vec![entity(Type::Bold, offset, length)];
            if length < 0 || offset < 0 || (length > 0 && length + offset > size) {
                check_fix_formatted_text_fails(str, &entities, true, false, false, false);
                check_fix_formatted_text_fails(str, &entities, false, false, false, true);
                continue;
            }

            let mut fixed_entities = Vec::new();
            if length > 0 {
                fixed_entities.push(entity(Type::Bold, offset, length));
            }

            check_fix_formatted_text(
                str,
                &entities,
                str,
                &fixed_entities,
                true,
                false,
                false,
                false,
            );
            check_fix_formatted_text(
                str,
                &entities,
                str,
                &fixed_entities,
                false,
                false,
                false,
                true,
            );
        }
    }

    let str: &[u8] = b"abadcaba";
    for length in 1..=7 {
        for offset in 0..=8 - length {
            for length2 in 1..=7 {
                for offset2 in 0..=8 - length2 {
                    if offset != offset2 {
                        let entities = vec![
                            MessageEntity::new(Type::TextUrl, offset, length, b"t.me".to_vec()),
                            MessageEntity::new(Type::TextUrl, offset2, length2, b"t.me".to_vec()),
                            entity(Type::TextUrl, offset2 + length2, 1),
                        ];
                        let mut fixed_entities = entities.clone();
                        fixed_entities.pop();
                        sort(
                            &mut fixed_entities,
                            MessageEntity::less,
                            &mut Recorder::default(),
                        );
                        if fixed_entities[0].offset + fixed_entities[0].length
                            > fixed_entities[1].offset
                        {
                            fixed_entities.pop();
                        }
                        check_fix_formatted_text(
                            str,
                            &entities,
                            str,
                            &fixed_entities,
                            false,
                            false,
                            false,
                            false,
                        );
                    }
                }
            }
        }
    }

    for text in [
        " \n \u{27a1}\u{fe0f} \u{27a1}\u{fe0f} \u{27a1}\u{fe0f} \u{27a1}\u{fe0f}  \n ",
        "\n\n\nab cd ef gh        ",
    ] {
        let str = text.as_bytes();
        let mut entities = Vec::new();
        let mut fixed_entities = Vec::new();

        let length = i32::try_from(utf8_utf16_length(str)).expect("a short text");
        for i in 0..10 {
            if (i + 1) * 3 + 2 <= length {
                entities.push(entity(Type::Bold, (i + 1) * 3, 2));
            }
            if (i + 2) * 3 <= length {
                entities.push(entity(Type::Italic, (i + 1) * 3 + 2, 1));
            }

            if i < 4 {
                fixed_entities.push(entity(Type::Bold, i * 3, 2));
            }
            if i < 3 {
                fixed_entities.push(entity(Type::Italic, i * 3 + 2, 1));
            }
        }

        check_fix_formatted_text(
            str,
            &entities,
            utf8_utf16_substr(str, 3, 11),
            &fixed_entities,
            false,
            false,
            false,
            false,
        );
    }

    let texts: [&[u8]; 6] = [b"\t", b"\r", b"\n", b"\t ", b"\r ", b"\n "];
    for text in texts {
        for r#type in [Type::Bold, Type::TextUrl] {
            check_fix_formatted_text(
                text,
                &[MessageEntity::new(
                    r#type,
                    0,
                    1,
                    b"http://telegram.org/".to_vec(),
                )],
                b"",
                &[],
                true,
                false,
                false,
                true,
            );
        }
    }
    check_fix_formatted_text(
        b"\r ",
        &[entity(Type::Bold, 0, 2), entity(Type::Underline, 0, 1)],
        b"",
        &[],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"a \r",
        &[entity(Type::Bold, 0, 3), entity(Type::Underline, 2, 1)],
        b"a ",
        &[entity(Type::Bold, 0, 2)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"a \r ",
        &[entity(Type::Bold, 0, 4), entity(Type::Underline, 2, 1)],
        b"a  ",
        &[entity(Type::Bold, 0, 3)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"a \r b",
        &[entity(Type::Bold, 0, 5), entity(Type::Underline, 2, 1)],
        b"a  b",
        &[entity(Type::Bold, 0, 4)],
        true,
        false,
        false,
        true,
    );

    check_fix_formatted_text(
        b"a\rbc\r",
        &[
            entity(Type::Italic, 0, 1),
            entity(Type::Bold, 0, 2),
            entity(Type::Italic, 3, 2),
            entity(Type::Bold, 3, 1),
        ],
        b"abc",
        &[
            entity(Type::Bold, 0, 1),
            entity(Type::Italic, 0, 1),
            entity(Type::Bold, 2, 1),
            entity(Type::Italic, 2, 1),
        ],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"a ",
        &[entity(Type::Italic, 0, 2), entity(Type::Bold, 0, 1)],
        b"a",
        &[entity(Type::Bold, 0, 1), entity(Type::Italic, 0, 1)],
        false,
        false,
        false,
        false,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 1, 1), entity(Type::Italic, 0, 1)],
        b"abc",
        &[entity(Type::Italic, 0, 2)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 1, 1), entity(Type::Italic, 1, 1)],
        b"abc",
        &[entity(Type::Italic, 1, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 0, 2), entity(Type::Italic, 1, 2)],
        b"abc",
        &[entity(Type::Italic, 0, 3)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 0, 2), entity(Type::Italic, 2, 1)],
        b"abc",
        &[entity(Type::Italic, 0, 3)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 0, 1), entity(Type::Italic, 2, 1)],
        b"abc",
        &[entity(Type::Italic, 0, 1), entity(Type::Italic, 2, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 0, 2), entity(Type::Bold, 1, 2)],
        b"abc",
        &[
            entity(Type::Italic, 0, 1),
            entity(Type::Bold, 1, 2),
            entity(Type::Italic, 1, 1),
        ],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 0, 2), entity(Type::Bold, 2, 1)],
        b"abc",
        &[entity(Type::Italic, 0, 2), entity(Type::Bold, 2, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Italic, 0, 1), entity(Type::Bold, 2, 1)],
        b"abc",
        &[entity(Type::Italic, 0, 1), entity(Type::Bold, 2, 1)],
        true,
        false,
        false,
        true,
    );
    // Upstream checks here that the mentions find_entities() finds in
    // "@tests @tests" split the italic around them, which the port leaves out.

    // These model the markup __a~b~__.
    check_fix_formatted_text(
        b"ab",
        &[
            entity(Type::Underline, 0, 2),
            entity(Type::Strikethrough, 1, 1),
        ],
        b"ab",
        &[
            entity(Type::Underline, 0, 1),
            entity(Type::Underline, 1, 1),
            entity(Type::Strikethrough, 1, 1),
        ],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"ab",
        &[
            entity(Type::Underline, 0, 1),
            entity(Type::Underline, 1, 1),
            entity(Type::Strikethrough, 1, 1),
        ],
        b"ab",
        &[
            entity(Type::Underline, 0, 1),
            entity(Type::Underline, 1, 1),
            entity(Type::Strikethrough, 1, 1),
        ],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"ab",
        &[
            entity(Type::Strikethrough, 0, 2),
            entity(Type::Underline, 1, 1),
        ],
        b"ab",
        &[
            entity(Type::Strikethrough, 0, 1),
            entity(Type::Underline, 1, 1),
            entity(Type::Strikethrough, 1, 1),
        ],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"ab",
        &[
            entity(Type::Strikethrough, 0, 1),
            entity(Type::Strikethrough, 1, 1),
            entity(Type::Underline, 1, 1),
        ],
        b"ab",
        &[
            entity(Type::Strikethrough, 0, 1),
            entity(Type::Underline, 1, 1),
            entity(Type::Strikethrough, 1, 1),
        ],
        true,
        false,
        false,
        true,
    );

    // These model the markup __||a||b__.
    check_fix_formatted_text(
        b"ab",
        &[entity(Type::Underline, 0, 2), entity(Type::Spoiler, 0, 1)],
        b"ab",
        &[entity(Type::Underline, 0, 2), entity(Type::Spoiler, 0, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"ab",
        &[
            entity(Type::Underline, 0, 1),
            entity(Type::Underline, 1, 1),
            entity(Type::Spoiler, 0, 1),
        ],
        b"ab",
        &[entity(Type::Underline, 0, 2), entity(Type::Spoiler, 0, 1)],
        true,
        false,
        false,
        true,
    );

    // These model the markup _*a*_\r_*b*_.
    check_fix_formatted_text(
        b"a\rb",
        &[
            entity(Type::Bold, 0, 1),
            entity(Type::Italic, 0, 1),
            entity(Type::Bold, 2, 1),
            entity(Type::Italic, 2, 1),
        ],
        b"ab",
        &[entity(Type::Bold, 0, 2), entity(Type::Italic, 0, 2)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"a\nb",
        &[
            entity(Type::Bold, 0, 1),
            entity(Type::Italic, 0, 1),
            entity(Type::Bold, 2, 1),
            entity(Type::Italic, 2, 1),
        ],
        b"a\nb",
        &[
            entity(Type::Bold, 0, 1),
            entity(Type::Italic, 0, 1),
            entity(Type::Bold, 2, 1),
            entity(Type::Italic, 2, 1),
        ],
        true,
        false,
        false,
        true,
    );

    // These model the markup ||`a`||.
    check_fix_formatted_text(
        b"a",
        &[entity(Type::Pre, 0, 1), entity(Type::Spoiler, 0, 1)],
        b"a",
        &[entity(Type::Pre, 0, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"a",
        &[entity(Type::Spoiler, 0, 1), entity(Type::Pre, 0, 1)],
        b"a",
        &[entity(Type::Pre, 0, 1)],
        true,
        false,
        false,
        true,
    );

    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Pre, 0, 3), entity(Type::Strikethrough, 1, 1)],
        b"abc",
        &[entity(Type::Pre, 0, 3)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Pre, 1, 1), entity(Type::Strikethrough, 0, 3)],
        b"abc",
        &[
            entity(Type::Strikethrough, 0, 1),
            entity(Type::Pre, 1, 1),
            entity(Type::Strikethrough, 2, 1),
        ],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Pre, 1, 1), entity(Type::Strikethrough, 1, 2)],
        b"abc",
        &[entity(Type::Pre, 1, 1), entity(Type::Strikethrough, 2, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Pre, 1, 1), entity(Type::Strikethrough, 0, 2)],
        b"abc",
        &[entity(Type::Strikethrough, 0, 1), entity(Type::Pre, 1, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::Pre, 0, 3), entity(Type::BlockQuote, 1, 1)],
        b"abc",
        &[entity(Type::BlockQuote, 1, 1)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"abc",
        &[entity(Type::BlockQuote, 0, 3), entity(Type::Pre, 1, 1)],
        b"abc",
        &[entity(Type::BlockQuote, 0, 3), entity(Type::Pre, 1, 1)],
        true,
        false,
        false,
        true,
    );

    // Upstream first checks that find_entities() finds the URL in
    // "example.com", which the port leaves out.
    check_fix_formatted_text(
        b"example.com",
        &[entity(Type::Pre, 0, 3)],
        b"example.com",
        &[entity(Type::Pre, 0, 3)],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"example.com",
        &[entity(Type::BlockQuote, 0, 3)],
        b"example.com",
        &[entity(Type::BlockQuote, 0, 3)],
        true,
        false,
        false,
        true,
    );
    // Upstream then checks how that URL joins a blockquote and an italic over
    // the whole text, an italic over its start, and an italic over a text
    // that holds more than the URL, which the port leaves out.

    let mut random = Random { state: 20_261_220 };
    for test_n in 0..100_000_usize {
        let is_url = random.fast_bool();
        // Upstream also notes where the URL lies, which the check the port
        // leaves out below reads.
        let mut str = if is_url {
            let mut str = vec![b'a'; usize::try_from(random.fast(1, 5)).expect("a count")];
            str.extend_from_slice(b":example.com:");
            str.extend(vec![
                b'a';
                usize::try_from(random.fast(1, 5)).expect("a count")
            ]);
            str
        } else {
            vec![b'a'; usize::try_from(random.fast(1, 20)).expect("a count")]
        };

        let n = random.fast(1, 20);
        let size = i32::try_from(str.len()).expect("a short text");
        let mut entities = Vec::new();
        for _ in 0..n {
            let r#type = random.fast(4, Type::Size as i32 - 1);
            let offset = random.fast(0, size - 1);
            let mut max_length = size - offset;
            if (test_n & 1) != 0 && max_length > 4 {
                max_length = 4;
            }
            let length = random.fast(0, max_length);
            entities.push(entity(entity_type(r#type), offset, length));
        }

        let get_type_mask = |length: usize, entities: &[MessageEntity]| {
            let mut result = vec![0_i32; length];
            for entity in entities {
                for pos in 0..entity.length {
                    let index = usize::try_from(entity.offset + pos).expect("an offset");
                    result[index] |= 1 << entity.r#type as i32;
                }
            }
            result
        };
        let input = (String::from_utf8_lossy(&str).into_owned(), entities.clone());
        let old_type_mask = get_type_mask(str.len(), &entities);
        let result = fix_formatted_text(
            &mut str,
            &mut entities,
            false,
            false,
            false,
            true,
            true,
            false,
            None,
            &mut Recorder::default(),
        );
        assert!(result.is_ok(), "{input:?}: {result:?}");
        let new_type_mask = get_type_mask(str.len(), &entities);
        let splittable_mask = (1 << 5) | (1 << 6) | (1 << 14) | (1 << 15) | (1 << 19);
        let pre_mask = (1 << 7) | (1 << 8) | (1 << 9);
        for (old_mask, new_mask) in old_type_mask.iter().zip(&new_type_mask) {
            if (new_mask & pre_mask) != 0 {
                assert_eq!(0, new_mask & splittable_mask, "{input:?}");
            } else {
                assert_eq!(
                    old_mask & splittable_mask,
                    new_mask & splittable_mask,
                    "{input:?}"
                );
            }
        }
        // Upstream checks here that the URL find_entities() finds survives
        // unless an entity other than a splittable one or a blockquote around it
        // intersects it, which the port leaves out.

        for (i, first) in entities.iter().enumerate() {
            let type_mask = 1 << first.r#type as i32;
            for second in &entities[i + 1..] {
                assert!(
                    second.offset > first.offset
                        || (second.offset == first.offset && second.length <= first.length),
                    "entities out of order in {input:?}"
                );

                assert!(
                    second.offset >= first.offset + first.length
                        || second.offset + second.length <= first.offset + first.length,
                    "intersecting entities in {input:?}"
                );

                if second.offset < first.offset + first.length {
                    assert_ne!(
                        second.r#type, first.r#type,
                        "nested entities of one type in {input:?}"
                    );

                    assert_eq!(
                        type_mask & pre_mask,
                        0,
                        "an entity inside a pre entity in {input:?}"
                    );

                    if (type_mask & splittable_mask) == 0
                        && first.r#type != Type::BlockQuote
                        && first.r#type != Type::ExpandableBlockQuote
                    {
                        assert_ne!(
                            (1 << second.r#type as i32) & splittable_mask,
                            0,
                            "a non-splittable entity inside a continuous one in {input:?}"
                        );
                    }
                }
            }
        }
    }

    check_fix_formatted_text(
        b"\xe2\x80\x8f\xe2\x80\x8f  \xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8c \
          \xe2\x80\x8f\xe2\x80\x8e \xe2\x80\x8f a",
        &[],
        b"\xe2\x80\x8c\xe2\x80\x8f  \xe2\x80\x8c\xe2\x80\x8c\xe2\x80\x8e\xe2\x80\x8c \
          \xe2\x80\x8c\xe2\x80\x8e \xe2\x80\x8f a",
        &[],
        true,
        false,
        false,
        true,
    );
    check_fix_formatted_text_fails(
        b"\xe2\x80\x8f\xe2\x80\x8f  \xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8c \
          \xe2\x80\x8f\xe2\x80\x8e \xe2\x80\x8f",
        &[],
        false,
        false,
        false,
        true,
    );
    check_fix_formatted_text(
        b"\xe2\x80\x8f\xe2\x80\x8f  \xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8e\xe2\x80\x8c \
          \xe2\x80\x8f\xe2\x80\x8e \xe2\x80\x8f",
        &[],
        b"",
        &[],
        true,
        false,
        false,
        true,
    );
}

// Ported from test/message_entities.cpp,
// check_parse_html(td::string text, const td::string &result).
fn check_parse_html(text: impl AsRef<[u8]>, result: impl AsRef<[u8]>, entities: &[MessageEntity]) {
    let shown = String::from_utf8_lossy(text.as_ref()).into_owned();
    let mut text = text.as_ref().to_vec();
    let r_entities = parse_html(&mut text, &mut Recorder::default());
    let parsed = r_entities.unwrap_or_else(|err| panic!("{shown:?}: {err:?}"));
    assert_eq!(entities, parsed.as_slice(), "{shown:?}");
    assert_eq!(result.as_ref(), text.as_slice(), "{shown:?}");
}

// Ported from test/message_entities.cpp,
// check_parse_html(td::string text, td::Slice error_message).
fn check_parse_html_fails(text: impl AsRef<[u8]>, error_message: impl AsRef<[u8]>) {
    let shown = String::from_utf8_lossy(text.as_ref()).into_owned();
    let mut text = text.as_ref().to_vec();
    let r_entities = parse_html(&mut text, &mut Recorder::default());
    let err = r_entities.expect_err(&shown);
    assert_eq!(400, err.code(), "{shown:?}");
    assert_eq!(error_message.as_ref(), err.message(), "{shown:?}");
}

// Ported from test/message_entities.cpp, TEST(MessageEntities, parse_html).
#[test]
fn message_entities_parse_html() {
    let invalid_surrogate_pair_error_message = "Text contains invalid Unicode characters after \
                                                decoding HTML entities, check for unmatched \
                                                surrogate code units";
    check_parse_html_fails("&#57311;", invalid_surrogate_pair_error_message);
    check_parse_html_fails("&#xDFDF;", invalid_surrogate_pair_error_message);
    check_parse_html_fails("&#xDFDF", invalid_surrogate_pair_error_message);
    check_parse_html_fails("🏟 🏟&lt;<abacaba", "Unclosed start tag at byte offset 13");
    check_parse_html_fails(
        "🏟 🏟&lt;<abac aba>",
        "Unsupported start tag \"abac\" at byte offset 13",
    );
    check_parse_html_fails(
        "🏟 🏟&lt;<abac>",
        "Unsupported start tag \"abac\" at byte offset 13",
    );
    check_parse_html_fails(
        "🏟 🏟&lt;<i   =aba>",
        "Empty attribute name in the tag \"i\" at byte offset 13",
    );
    check_parse_html_fails(
        "🏟 🏟&lt;<i    aba>",
        "Can't find end tag corresponding to start tag \"i\"",
    );
    check_parse_html_fails(
        "🏟 🏟&lt;<i    aba  =  ",
        "Unclosed start tag \"i\" at byte offset 13",
    );
    check_parse_html_fails(
        "🏟 🏟&lt;<i    aba  =  190azAz-.,",
        "Unexpected end of name token at byte offset 27",
    );
    check_parse_html_fails(
        "🏟 🏟&lt;<i    aba  =  \"&lt;&gt;&quot;>",
        "Unclosed start tag at byte offset 13",
    );
    check_parse_html_fails(
        "🏟 🏟&lt;<i    aba  =  '&lt;&gt;&quot;>",
        "Unclosed start tag at byte offset 13",
    );
    check_parse_html_fails("🏟 🏟&lt;</", "Unexpected end tag at byte offset 13");
    check_parse_html_fails("🏟 🏟&lt;<b></b></", "Unexpected end tag at byte offset 20");
    check_parse_html_fails("🏟 🏟&lt;<i>a</i   ", "Unclosed end tag at byte offset 17");
    check_parse_html_fails(
        "🏟 🏟&lt;<i>a</em   >",
        "Unmatched end tag at byte offset 17, expected \"</i>\", found \"</em>\"",
    );

    check_parse_html("", "", &[]);
    check_parse_html("➡️ ➡️", "➡️ ➡️", &[]);
    check_parse_html(
        "&ge;&lt;&gt;&amp;&quot;&laquo;&raquo;&#12345678;",
        "&ge;<>&\"&laquo;&raquo;&#12345678;",
        &[],
    );
    check_parse_html("&Or;", "&Or;", &[]);
    check_parse_html("&#x41;&#X41;&#x1F600;&#X1f600;&#65;", "AA😀😀A", &[]);
    check_parse_html(
        "➡️ ➡️<i>➡️ ➡️</i>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Italic, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<em>➡️ ➡️</em>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Italic, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Bold, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<strong>➡️ ➡️</strong>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Bold, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<u>➡️ ➡️</u>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Underline, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<ins>➡️ ➡️</ins>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Underline, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<s>➡️ ➡️</s>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Strikethrough, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<strike>➡️ ➡️</strike>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Strikethrough, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<del>➡️ ➡️</del>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::Strikethrough, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<blockquote>➡️ ➡️</blockquote>",
        "➡️ ➡️➡️ ➡️",
        &[entity(Type::BlockQuote, 5, 5)],
    );
    check_parse_html(
        "➡️ ➡️<i>➡️ ➡️</i><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[entity(Type::Italic, 5, 5), entity(Type::Bold, 10, 5)],
    );
    check_parse_html("🏟 🏟<i>🏟 &lt🏟</i>", "🏟 🏟🏟 <🏟", &[entity(Type::Italic, 5, 6)]);
    check_parse_html(
        "🏟 🏟<i>🏟 &gt;<b aba   =   caba>&lt🏟</b></i>",
        "🏟 🏟🏟 ><🏟",
        &[entity(Type::Italic, 5, 7), entity(Type::Bold, 9, 3)],
    );
    check_parse_html(
        "🏟 🏟&lt;<i    aba  =  190azAz-.   >a</i>",
        "🏟 🏟<a",
        &[entity(Type::Italic, 6, 1)],
    );
    check_parse_html(
        "🏟 🏟&lt;<i    aba  =  190azAz-.>a</i>",
        "🏟 🏟<a",
        &[entity(Type::Italic, 6, 1)],
    );
    check_parse_html(
        "🏟 🏟&lt;<i    aba  =  \"&lt;&gt;&quot;\">a</i>",
        "🏟 🏟<a",
        &[entity(Type::Italic, 6, 1)],
    );
    check_parse_html(
        "🏟 🏟&lt;<i    aba  =  '&lt;&gt;&quot;'>a</i>",
        "🏟 🏟<a",
        &[entity(Type::Italic, 6, 1)],
    );
    check_parse_html(
        "🏟 🏟&lt;<i    aba  =  '&lt;&gt;&quot;'>a</>",
        "🏟 🏟<a",
        &[entity(Type::Italic, 6, 1)],
    );
    check_parse_html(
        "🏟 🏟&lt;<i>🏟 🏟&lt;</>",
        "🏟 🏟<🏟 🏟<",
        &[entity(Type::Italic, 6, 6)],
    );
    check_parse_html("🏟 🏟&lt;<i>a</    >", "🏟 🏟<a", &[entity(Type::Italic, 6, 1)]);
    check_parse_html("🏟 🏟&lt;<i>a</i   >", "🏟 🏟<a", &[entity(Type::Italic, 6, 1)]);
    check_parse_html("🏟 🏟&lt;<b></b>", "🏟 🏟<", &[]);
    check_parse_html("<i>\t</i>", "\t", &[entity(Type::Italic, 0, 1)]);
    check_parse_html("<i>\r</i>", "\r", &[entity(Type::Italic, 0, 1)]);
    check_parse_html("<i>\n</i>", "\n", &[entity(Type::Italic, 0, 1)]);
    check_parse_html(
        "➡️ ➡️<span class = \"tg-spoiler\">➡️ ➡️</span><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[entity(Type::Spoiler, 5, 5), entity(Type::Bold, 10, 5)],
    );
    check_parse_html(
        "🏟 🏟<span class=\"tg-spoiler\">🏟 &lt🏟</span>",
        "🏟 🏟🏟 <🏟",
        &[entity(Type::Spoiler, 5, 6)],
    );
    check_parse_html(
        "🏟 🏟<span class=\"tg-spoiler\">🏟 &gt;<b aba   =   caba>&lt🏟</b></span>",
        "🏟 🏟🏟 ><🏟",
        &[entity(Type::Spoiler, 5, 7), entity(Type::Bold, 9, 3)],
    );
    check_parse_html(
        "➡️ ➡️<tg-spoiler>➡️ ➡️</tg-spoiler><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[entity(Type::Spoiler, 5, 5), entity(Type::Bold, 10, 5)],
    );
    check_parse_html(
        "🏟 🏟<tg-spoiler>🏟 &lt🏟</tg-spoiler>",
        "🏟 🏟🏟 <🏟",
        &[entity(Type::Spoiler, 5, 6)],
    );
    check_parse_html(
        "🏟 🏟<tg-spoiler>🏟 &gt;<b aba   =   caba>&lt🏟</b></tg-spoiler>",
        "🏟 🏟🏟 ><🏟",
        &[entity(Type::Spoiler, 5, 7), entity(Type::Bold, 9, 3)],
    );
    check_parse_html(
        "<a href=telegram.org>\t</a>",
        "\t",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_html(
        "<a href=telegram.org>\r</a>",
        "\r",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_html(
        "<a href=telegram.org>\n</a>",
        "\n",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_html(
        "<code><i><b> </b></i></code><i><b><code> </code></b></i>",
        "  ",
        &[
            entity(Type::Code, 0, 1),
            entity(Type::Bold, 0, 1),
            entity(Type::Italic, 0, 1),
            entity(Type::Code, 1, 1),
            entity(Type::Bold, 1, 1),
            entity(Type::Italic, 1, 1),
        ],
    );
    check_parse_html(
        "<i><b> </b> <code> </code></i>",
        "   ",
        &[
            entity(Type::Italic, 0, 3),
            entity(Type::Bold, 0, 1),
            entity(Type::Code, 2, 1),
        ],
    );
    check_parse_html(
        "<a href=telegram.org> </a>",
        " ",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_html(
        "<a href  =\"telegram.org\"   > </a>",
        " ",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_html(
        "<a   href=  'telegram.org'   > </a>",
        " ",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_html(
        "<a   href=  'telegram.org?&lt;'   > </a>",
        " ",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/?<".into(),
        )],
    );
    check_parse_html("<a> </a>", " ", &[]);
    check_parse_html("<a>telegram.org </a>", "telegram.org ", &[]);
    check_parse_html(
        "<a>telegram.org</a>",
        "telegram.org",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            12,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_html(
        "<a>https://telegram.org/asdsa?asdasdwe#12e3we</a>",
        "https://telegram.org/asdsa?asdasdwe#12e3we",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            42,
            "https://telegram.org/asdsa?asdasdwe#12e3we".into(),
        )],
    );
    check_parse_html(
        "🏟 🏟&lt;<pre  >🏟 🏟&lt;</>",
        "🏟 🏟<🏟 🏟<",
        &[entity(Type::Pre, 6, 6)],
    );
    check_parse_html(
        "🏟 🏟&lt;<code >🏟 🏟&lt;</>",
        "🏟 🏟<🏟 🏟<",
        &[entity(Type::Code, 6, 6)],
    );
    check_parse_html(
        "🏟 🏟&lt;<pre><code>🏟 🏟&lt;</code></>",
        "🏟 🏟<🏟 🏟<",
        &[entity(Type::Pre, 6, 6), entity(Type::Code, 6, 6)],
    );
    check_parse_html(
        "🏟 🏟&lt;<pre><code class=\"language-\">🏟 🏟&lt;</code></>",
        "🏟 🏟<🏟 🏟<",
        &[entity(Type::Pre, 6, 6), entity(Type::Code, 6, 6)],
    );
    check_parse_html(
        "🏟 🏟&lt;<pre><code class=\"language-fift\">🏟 🏟&lt;</></>",
        "🏟 🏟<🏟 🏟<",
        &[MessageEntity::new(Type::PreCode, 6, 6, "fift".into())],
    );
    check_parse_html(
        "🏟 🏟&lt;<code class=\"language-fift\"><pre>🏟 🏟&lt;</></>",
        "🏟 🏟<🏟 🏟<",
        &[MessageEntity::new(Type::PreCode, 6, 6, "fift".into())],
    );
    check_parse_html(
        "🏟 🏟&lt;<pre><code class=\"language-fift\">🏟 🏟&lt;</> </>",
        "🏟 🏟<🏟 🏟< ",
        &[entity(Type::Pre, 6, 7), entity(Type::Code, 6, 6)],
    );
    check_parse_html(
        "🏟 🏟&lt;<pre> <code class=\"language-fift\">🏟 🏟&lt;</></>",
        "🏟 🏟< 🏟 🏟<",
        &[entity(Type::Pre, 6, 7), entity(Type::Code, 7, 6)],
    );
    check_parse_html(
        "➡️ ➡️<tg-emoji emoji-id = \"12345\">➡️ ➡️</tg-emoji><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 5, 5, CustomEmojiId::new(12345)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "🏟 🏟<tg-emoji emoji-id=\"54321\">🏟 &lt🏟</tg-emoji>",
        "🏟 🏟🏟 <🏟",
        &[MessageEntity::with_custom_emoji_id(
            Type::CustomEmoji,
            5,
            6,
            CustomEmojiId::new(54321),
        )],
    );
    check_parse_html(
        "🏟 🏟<b aba   =   caba><tg-emoji emoji-id=\"1\">🏟</tg-emoji>1</b>",
        "🏟 🏟🏟1",
        &[
            entity(Type::Bold, 5, 3),
            MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 5, 2, CustomEmojiId::new(1)),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"r\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 1)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"t\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 2)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"T\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 4)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"d\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 8)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"D\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 16)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"w\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 32)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"W\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 32)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"tttTTdDwW\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[
            MessageEntity::with_date(Type::FormattedDate, 5, 5, FormattedDate::new(12345, 62)),
            entity(Type::Bold, 10, 5),
        ],
    );
    check_parse_html_fails(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"rt\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "Invalid date format used",
    );
    check_parse_html_fails(
        "➡️ ➡️<tg-time unix = \"12345\", format = \"ts\">➡️ ➡️</tg-time><b>➡️ ➡️</b>",
        "Invalid date format used",
    );
    check_parse_html(
        "<blockquote   cite=\"\" askdlbas nasjdbaj nj12b3>a&lt;<pre  >b;</></>",
        "a<b;",
        &[entity(Type::BlockQuote, 0, 4), entity(Type::Pre, 2, 2)],
    );
    check_parse_html(
        "<blockquote   expandable>a&lt;<pre  >b;</></>",
        "a<b;",
        &[
            entity(Type::ExpandableBlockQuote, 0, 4),
            entity(Type::Pre, 2, 2),
        ],
    );
    check_parse_html(
        "<blockquote   expandable   asd>a&lt;<pre  >b;</></>",
        "a<b;",
        &[
            entity(Type::ExpandableBlockQuote, 0, 4),
            entity(Type::Pre, 2, 2),
        ],
    );
    check_parse_html(
        "<blockquote   expandable=false>a&lt;<pre  >b;</></>",
        "a<b;",
        &[
            entity(Type::ExpandableBlockQuote, 0, 4),
            entity(Type::Pre, 2, 2),
        ],
    );
}

// Ported from test/message_entities.cpp,
// check_parse_markdown(td::string text, const td::string &result).
fn check_parse_markdown(
    text: impl AsRef<[u8]>,
    result: impl AsRef<[u8]>,
    entities: &[MessageEntity],
) {
    let shown = String::from_utf8_lossy(text.as_ref()).into_owned();
    let mut text = text.as_ref().to_vec();
    let r_entities = parse_markdown_v2(&mut text, &mut Recorder::default());
    let parsed = r_entities.unwrap_or_else(|err| panic!("{shown:?}: {err:?}"));
    assert_eq!(entities, parsed.as_slice(), "{shown:?}");
    assert_eq!(result.as_ref(), text.as_slice(), "{shown:?}");
}

// Ported from test/message_entities.cpp,
// check_parse_markdown(td::string text, td::Slice error_message).
fn check_parse_markdown_fails(text: impl AsRef<[u8]>, error_message: impl AsRef<[u8]>) {
    let shown = String::from_utf8_lossy(text.as_ref()).into_owned();
    let mut text = text.as_ref().to_vec();
    let r_entities = parse_markdown_v2(&mut text, &mut Recorder::default());
    let err = r_entities.expect_err(&shown);
    assert_eq!(400, err.code(), "{shown:?}");
    assert_eq!(error_message.as_ref(), err.message(), "{shown:?}");
}

// Ported from test/message_entities.cpp,
// TEST(MessageEntities, parse_markdown).
#[test]
fn message_entities_parse_markdown() {
    let reserved_characters = b"]()>#+-=|{}.!";
    let begin_characters = b"_*[~`>";
    for c in 1..126_u8 {
        if begin_characters.contains(&c) {
            continue;
        }

        let text = [c];
        if !reserved_characters.contains(&c) {
            check_parse_markdown(text, text, &[]);
        } else {
            check_parse_markdown_fails(
                text,
                [
                    b"Character '".as_slice(),
                    &[c],
                    b"' is reserved and must be escaped with the preceding '\\'",
                ]
                .concat(),
            );

            let escaped_text = [b'\\', c];
            check_parse_markdown(escaped_text, text, &[]);
        }
    }

    check_parse_markdown_fails(
        "🏟 🏟_abacaba",
        "Can't find end of Italic entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "🏟 🏟_abac * asd ",
        "Can't find end of Bold entity at byte offset 15",
    );
    check_parse_markdown_fails(
        "🏟 🏟_abac * asd _",
        "Can't find end of Italic entity at byte offset 21",
    );
    check_parse_markdown_fails("🏟 🏟`", "Can't find end of Code entity at byte offset 9");
    check_parse_markdown_fails("🏟 🏟```", "Can't find end of Pre entity at byte offset 9");
    check_parse_markdown_fails("🏟 🏟```a", "Can't find end of Pre entity at byte offset 9");
    check_parse_markdown_fails(
        "🏟 🏟```a ",
        "Can't find end of PreCode entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "🏟 🏟__🏟 🏟_",
        "Can't find end of Italic entity at byte offset 20",
    );
    check_parse_markdown_fails(
        "🏟 🏟_🏟 🏟__",
        "Can't find end of Underline entity at byte offset 19",
    );
    check_parse_markdown_fails(
        "🏟 🏟```🏟 🏟`",
        "Can't find end of Code entity at byte offset 21",
    );
    check_parse_markdown_fails(
        "🏟 🏟```🏟 🏟_",
        "Can't find end of PreCode entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "🏟 🏟```🏟 🏟\\`",
        "Can't find end of PreCode entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "[telegram\\.org](asd\\)",
        "Can't find end of a URL at byte offset 16",
    );
    check_parse_markdown_fails(
        "[telegram\\.org](",
        "Can't find end of a URL at byte offset 16",
    );
    check_parse_markdown_fails(
        "[telegram\\.org](asd",
        "Can't find end of a URL at byte offset 16",
    );
    check_parse_markdown_fails(
        "🏟 🏟__🏟 _🏟___",
        "Can't find end of Italic entity at byte offset 23",
    );
    check_parse_markdown_fails(
        "🏟 🏟__",
        "Can't find end of Underline entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "🏟 🏟||test\\|",
        "Can't find end of Spoiler entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "🏟 🏟!",
        "Character '!' is reserved and must be escaped with the preceding '\\'",
    );
    check_parse_markdown_fails(
        "🏟 🏟>",
        "Character '>' is reserved and must be escaped with the preceding '\\'",
    );
    check_parse_markdown_fails(
        "🏟 🏟![",
        "Can't find end of CustomEmoji entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍",
        "Can't find end of CustomEmoji entity at byte offset 9",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍]",
        "The entity must contain a tg://emoji or tg://time URL",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://emoji?id=1234",
        "Can't find end of a URL at byte offset 17",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](t://emoji?id=1234)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg:emojis?id=1234)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://emoji#test)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://emoji?test=1#&id=25)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://emoji?test=1231&id=025)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://time?id=1234",
        "Can't find end of a URL at byte offset 17",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](t://time?id=1234)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg:times?id=1234)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://time#test)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://time?test=1#&date=25)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        "🏟 🏟![👍](tg://time?test=1231&date=025)",
        "Invalid tg://emoji or tg://time URL specified",
    );
    check_parse_markdown_fails(
        ">*b\n>ld \n>bo\nld*\nasd\ndef",
        "Can't find end of Bold entity at byte offset 1",
    );
    check_parse_markdown_fails(
        ">\n*a*>2",
        "Character '>' is reserved and must be escaped with the preceding '\\'",
    );
    check_parse_markdown_fails(
        ">asd\n>q||e||w||\n||asdad",
        "Can't find end of Spoiler entity at byte offset 16",
    );
    check_parse_markdown_fails(
        ">asd\n>q||ew\n||asdad",
        "Can't find end of Spoiler entity at byte offset 7",
    );
    check_parse_markdown_fails(
        ">asd\n>q||e||w__\n||asdad",
        "Can't find end of Underline entity at byte offset 13",
    );
    check_parse_markdown_fails(
        ">asd\n>q||e||w||a\n||asdad",
        "Can't find end of Spoiler entity at byte offset 13",
    );
    check_parse_markdown("", "", &[]);
    check_parse_markdown("\\\\", "\\", &[]);
    check_parse_markdown("\\\\\\", "\\\\", &[]);
    check_parse_markdown("\\\\\\\\\\_\\*\\`", "\\\\_*`", &[]);
    check_parse_markdown("➡️ ➡️", "➡️ ➡️", &[]);
    check_parse_markdown("🏟 🏟``", "🏟 🏟", &[]);
    check_parse_markdown(
        "🏟 🏟_abac \\* asd _",
        "🏟 🏟abac * asd ",
        &[entity(Type::Italic, 5, 11)],
    );
    check_parse_markdown("🏟 \\.🏟_🏟\\. 🏟_", "🏟 .🏟🏟. 🏟", &[entity(Type::Italic, 6, 6)]);
    check_parse_markdown(
        "\\\\\\a\\b\\c\\d\\e\\f\\1\\2\\3\\4\\➡️\\",
        "\\abcdef1234\\➡️\\",
        &[],
    );
    check_parse_markdown("➡️ ➡️_➡️ ➡️_", "➡️ ➡️➡️ ➡️", &[entity(Type::Italic, 5, 5)]);
    check_parse_markdown(
        "➡️ ➡️_➡️ ➡️_*➡️ ➡️*",
        "➡️ ➡️➡️ ➡️➡️ ➡️",
        &[entity(Type::Italic, 5, 5), entity(Type::Bold, 10, 5)],
    );
    check_parse_markdown("🏟 🏟_🏟 \\.🏟_", "🏟 🏟🏟 .🏟", &[entity(Type::Italic, 5, 6)]);
    check_parse_markdown(
        "🏟 🏟_🏟 *🏟*_",
        "🏟 🏟🏟 🏟",
        &[entity(Type::Italic, 5, 5), entity(Type::Bold, 8, 2)],
    );
    check_parse_markdown(
        "🏟 🏟_🏟 __🏟___",
        "🏟 🏟🏟 🏟",
        &[entity(Type::Italic, 5, 5), entity(Type::Underline, 8, 2)],
    );
    check_parse_markdown(
        "🏟 🏟__🏟 _🏟_ __",
        "🏟 🏟🏟 🏟 ",
        &[entity(Type::Underline, 5, 6), entity(Type::Italic, 8, 2)],
    );
    check_parse_markdown(
        "🏟 🏟__🏟 _🏟_\\___",
        "🏟 🏟🏟 🏟_",
        &[entity(Type::Underline, 5, 6), entity(Type::Italic, 8, 2)],
    );
    check_parse_markdown("🏟 🏟`🏟 🏟```", "🏟 🏟🏟 🏟", &[entity(Type::Code, 5, 5)]);
    check_parse_markdown(
        "🏟 🏟```🏟 🏟```",
        "🏟 🏟 🏟",
        &[MessageEntity::new(Type::PreCode, 5, 3, "🏟".into())],
    );
    check_parse_markdown(
        "🏟 🏟```🏟\n🏟```",
        "🏟 🏟🏟",
        &[MessageEntity::new(Type::PreCode, 5, 2, "🏟".into())],
    );
    check_parse_markdown(
        "🏟 🏟```🏟\r🏟```",
        "🏟 🏟🏟",
        &[MessageEntity::new(Type::PreCode, 5, 2, "🏟".into())],
    );
    check_parse_markdown(
        "🏟 🏟```🏟\n\r🏟```",
        "🏟 🏟🏟",
        &[MessageEntity::new(Type::PreCode, 5, 2, "🏟".into())],
    );
    check_parse_markdown(
        "🏟 🏟```🏟\r\n🏟```",
        "🏟 🏟🏟",
        &[MessageEntity::new(Type::PreCode, 5, 2, "🏟".into())],
    );
    check_parse_markdown(
        "🏟 🏟```🏟\n\n🏟```",
        "🏟 🏟\n🏟",
        &[MessageEntity::new(Type::PreCode, 5, 3, "🏟".into())],
    );
    check_parse_markdown(
        "🏟 🏟```🏟\r\r🏟```",
        "🏟 🏟\r🏟",
        &[MessageEntity::new(Type::PreCode, 5, 3, "🏟".into())],
    );
    check_parse_markdown(
        "🏟 🏟```🏟 \\\\\\`🏟```",
        "🏟 🏟 \\`🏟",
        &[MessageEntity::new(Type::PreCode, 5, 5, "🏟".into())],
    );
    check_parse_markdown("🏟 🏟**", "🏟 🏟", &[]);
    check_parse_markdown("||test||", "test", &[entity(Type::Spoiler, 0, 4)]);
    check_parse_markdown("🏟 🏟``", "🏟 🏟", &[]);
    check_parse_markdown("🏟 🏟``````", "🏟 🏟", &[]);
    check_parse_markdown("🏟 🏟____", "🏟 🏟", &[]);
    check_parse_markdown(
        "`_* *_`__*` `*__",
        "_* *_ ",
        &[
            entity(Type::Code, 0, 5),
            entity(Type::Code, 5, 1),
            entity(Type::Bold, 5, 1),
            entity(Type::Underline, 5, 1),
        ],
    );
    check_parse_markdown(
        "_* * ` `_",
        "   ",
        &[
            entity(Type::Italic, 0, 3),
            entity(Type::Bold, 0, 1),
            entity(Type::Code, 2, 1),
        ],
    );
    check_parse_markdown("[](telegram.org)", "", &[]);
    check_parse_markdown(
        "[ ](telegram.org)",
        " ",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            1,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_markdown("[ ](as)", " ", &[]);
    check_parse_markdown(
        "[telegram\\.org]",
        "telegram.org",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            12,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_markdown(
        "[telegram\\.org]a",
        "telegram.orga",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            12,
            "http://telegram.org/".into(),
        )],
    );
    check_parse_markdown(
        "[telegram\\.org](telegram.dog)",
        "telegram.org",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            12,
            "http://telegram.dog/".into(),
        )],
    );
    check_parse_markdown(
        "[telegram\\.org](https://telegram.dog?)",
        "telegram.org",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            12,
            "https://telegram.dog/?".into(),
        )],
    );
    check_parse_markdown(
        "[telegram\\.org](https://telegram.dog?\\\\\\()",
        "telegram.org",
        &[MessageEntity::new(
            Type::TextUrl,
            0,
            12,
            "https://telegram.dog/?\\(".into(),
        )],
    );
    check_parse_markdown("[telegram\\.org]()", "telegram.org", &[]);
    check_parse_markdown("[telegram\\.org](asdasd)", "telegram.org", &[]);
    check_parse_markdown(
        "[telegram\\.org](tg:user?id=123456)",
        "telegram.org",
        &[MessageEntity::with_user_id(0, 12, UserId::new(123456))],
    );
    check_parse_markdown(
        "🏟 🏟![👍](TG://EMoJI/?test=1231&id=25#id=32)a",
        "🏟 🏟👍a",
        &[MessageEntity::with_custom_emoji_id(
            Type::CustomEmoji,
            5,
            2,
            CustomEmojiId::new(25),
        )],
    );
    check_parse_markdown(
        "🏟 🏟![👍](TG://TiME/?test=1231&unix=25#unix=32)a",
        "🏟 🏟👍a",
        &[MessageEntity::with_date(
            Type::FormattedDate,
            5,
            2,
            FormattedDate::new(25, 0),
        )],
    );
    check_parse_markdown(
        "🏟 🏟![👍](TG://TiME/?test=1231&format=R&unix=25#unix=32)a",
        "🏟 🏟👍a",
        &[MessageEntity::with_date(
            Type::FormattedDate,
            5,
            2,
            FormattedDate::new(25, 1),
        )],
    );
    check_parse_markdown(
        "🏟 🏟![👍](TG://TiME/?test=1231&format=dt&unix=25#unix=32)a",
        "🏟 🏟👍a",
        &[MessageEntity::with_date(
            Type::FormattedDate,
            5,
            2,
            FormattedDate::new(25, 10),
        )],
    );
    check_parse_markdown(
        "🏟 🏟![👍](TG://TiME/?test=1231&format=DT&unix=25#unix=32)a",
        "🏟 🏟👍a",
        &[MessageEntity::with_date(
            Type::FormattedDate,
            5,
            2,
            FormattedDate::new(25, 20),
        )],
    );
    check_parse_markdown(
        "🏟 🏟![👍](TG://TiME/?test=1231&format=w&unix=25#unix=32)a",
        "🏟 🏟👍a",
        &[MessageEntity::with_date(
            Type::FormattedDate,
            5,
            2,
            FormattedDate::new(25, 32),
        )],
    );
    check_parse_markdown(
        "🏟 🏟![👍](TG://TiME/?test=1231&format=Wt&unix=25#unix=32)a",
        "🏟 🏟👍a",
        &[MessageEntity::with_date(
            Type::FormattedDate,
            5,
            2,
            FormattedDate::new(25, 34),
        )],
    );
    check_parse_markdown("> \n> \n>", " \n \n", &[entity(Type::BlockQuote, 0, 4)]);
    check_parse_markdown(
        "> \\>\n \\> \n>",
        " >\n > \n",
        &[entity(Type::BlockQuote, 0, 3)],
    );
    check_parse_markdown(
        "abc\n> \n> \n>\ndef",
        "abc\n \n \n\ndef",
        &[entity(Type::BlockQuote, 4, 5)],
    );
    check_parse_markdown(">", "", &[]);
    check_parse_markdown(">a", "a", &[entity(Type::BlockQuote, 0, 1)]);
    check_parse_markdown("\r>a", "\ra", &[entity(Type::BlockQuote, 1, 1)]);
    check_parse_markdown(
        "\r\r>\r\ra\r\n\r",
        "\r\r\r\ra\r\n\r",
        &[entity(Type::BlockQuote, 2, 5)],
    );
    check_parse_markdown(
        ">*bold _italic bold ~italic bold strikethrough ||italic bold strikethrough spoiler||~ \
         __underline italic bold___ bold*",
        "bold italic bold italic bold strikethrough italic bold strikethrough spoiler \
         underline italic bold bold",
        &[
            entity(Type::BlockQuote, 0, 103),
            entity(Type::Bold, 0, 103),
            entity(Type::Italic, 5, 93),
            entity(Type::Strikethrough, 17, 59),
            entity(Type::Spoiler, 43, 33),
            entity(Type::Underline, 77, 21),
        ],
    );
    check_parse_markdown(
        ">*b\n>ld \n>bo\n>ld*\nasd\ndef",
        "b\nld \nbo\nld\nasd\ndef",
        &[entity(Type::BlockQuote, 0, 12), entity(Type::Bold, 0, 11)],
    );
    check_parse_markdown(
        "*a\n>b\n>ld \n>bo\n>ld\nasd*\ndef",
        "a\nb\nld \nbo\nld\nasd\ndef",
        &[entity(Type::Bold, 0, 17), entity(Type::BlockQuote, 2, 12)],
    );
    check_parse_markdown(
        ">`b\n>ld \n>bo\nld`\n>asd\ndef",
        "b\n>ld \n>bo\nld\nasd\ndef",
        &[entity(Type::BlockQuote, 0, 18), entity(Type::Code, 0, 13)],
    );
    check_parse_markdown(
        "`>b\n>ld \n>bo\nld`\n>asd\ndef",
        ">b\n>ld \n>bo\nld\nasd\ndef",
        &[entity(Type::Code, 0, 14), entity(Type::BlockQuote, 15, 4)],
    );
    check_parse_markdown(">1", "1", &[entity(Type::BlockQuote, 0, 1)]);
    check_parse_markdown(">\n1", "\n1", &[entity(Type::BlockQuote, 0, 1)]);
    check_parse_markdown(
        ">\n\r>2",
        "\n\r2",
        &[
            entity(Type::BlockQuote, 0, 1),
            entity(Type::BlockQuote, 2, 1),
        ],
    );
    check_parse_markdown(
        ">\n**>2",
        "\n2",
        &[
            entity(Type::BlockQuote, 0, 1),
            entity(Type::BlockQuote, 1, 1),
        ],
    );
    check_parse_markdown(">**\n>2", "\n2", &[entity(Type::BlockQuote, 0, 2)]);
    check_parse_markdown(
        ">*abcd*",
        "abcd",
        &[entity(Type::BlockQuote, 0, 4), entity(Type::Bold, 0, 4)],
    );
    check_parse_markdown(
        ">*abcd*\n",
        "abcd\n",
        &[entity(Type::BlockQuote, 0, 5), entity(Type::Bold, 0, 4)],
    );
    check_parse_markdown(
        "*>abcd\n*",
        "abcd\n",
        &[entity(Type::BlockQuote, 0, 5), entity(Type::Bold, 0, 5)],
    );
    check_parse_markdown(
        "abc\n>def\n>def\n\r>ghi2\njkl",
        "abc\ndef\ndef\n\rghi2\njkl",
        &[
            entity(Type::BlockQuote, 4, 8),
            entity(Type::BlockQuote, 13, 5),
        ],
    );
    check_parse_markdown(
        ">asd\n>q||e||w||\nasdad",
        "asd\nqew\nasdad",
        &[
            entity(Type::ExpandableBlockQuote, 0, 8),
            entity(Type::Spoiler, 5, 1),
        ],
    );
    check_parse_markdown(
        ">asd\n>q||ew||\nasdad",
        "asd\nqew\nasdad",
        &[entity(Type::BlockQuote, 0, 8), entity(Type::Spoiler, 5, 2)],
    );
    check_parse_markdown(
        ">asd\r\n>q||e||w||\r\nasdad",
        "asd\r\nqew\r\nasdad",
        &[
            entity(Type::ExpandableBlockQuote, 0, 10),
            entity(Type::Spoiler, 6, 1),
        ],
    );
    check_parse_markdown(
        ">asd\r\n>q||ew||\r\nasdad",
        "asd\r\nqew\r\nasdad",
        &[entity(Type::BlockQuote, 0, 10), entity(Type::Spoiler, 6, 2)],
    );
    check_parse_markdown(
        ">asd\r\n>q||e||w||\r\n",
        "asd\r\nqew\r\n",
        &[
            entity(Type::ExpandableBlockQuote, 0, 10),
            entity(Type::Spoiler, 6, 1),
        ],
    );
    check_parse_markdown(
        ">asd\r\n>q||ew||\r\n",
        "asd\r\nqew\r\n",
        &[entity(Type::BlockQuote, 0, 10), entity(Type::Spoiler, 6, 2)],
    );
    check_parse_markdown(
        ">asd\r\n>q||e||w||",
        "asd\r\nqew",
        &[
            entity(Type::ExpandableBlockQuote, 0, 8),
            entity(Type::Spoiler, 6, 1),
        ],
    );
    check_parse_markdown(
        ">asd\r\n>q||ew||",
        "asd\r\nqew",
        &[entity(Type::BlockQuote, 0, 8), entity(Type::Spoiler, 6, 2)],
    );
    check_parse_markdown(">||", "", &[]);
}
