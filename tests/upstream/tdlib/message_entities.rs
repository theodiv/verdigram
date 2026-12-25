// Ported from test/message_entities.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::{Recorder, sort};
use crate::tdlib::message_entity::{MessageEntity, Type, fix_formatted_text};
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
