use super::*;

use crate::runtime::Event;
use crate::tdlib::option_manager::OptionManager;
use crate::upstream::pinned_source;

fn entity(r#type: Type, offset: i32, length: i32) -> MessageEntity {
    MessageEntity::new(r#type, offset, length, Vec::new())
}

fn between<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    let after = &source[source.find(start).unwrap_or_else(|| panic!("{start:?}")) + start.len()..];
    &after[..after.find(end).unwrap_or_else(|| panic!("{end:?}"))]
}

#[test]
fn priorities_follow_the_order_of_their_types() {
    for (index, (r#type, _)) in PRIORITIES.iter().enumerate() {
        assert_eq!(*r#type as usize, index, "{:?}", r#type);
    }
}

#[test]
fn priorities_match_the_pinned_source() {
    let Some(source) = pinned_source("td/telegram/MessageEntity.cpp") else {
        return;
    };
    // Each entry reads as `50 /*Mention*/`: the priority, then its type.
    let pinned: Vec<(String, i32)> = between(&source, "priorities[] = {", "};")
        .split(',')
        .map(|entry| {
            let (priority, name) = entry
                .split_once("/*")
                .unwrap_or_else(|| panic!("an entry that names no type: {entry:?}"));
            let name = name.trim().trim_end_matches("*/");
            let priority = priority
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("an entry without its priority: {entry:?}"));
            (name.to_owned(), priority)
        })
        .collect();
    let ported: Vec<(String, i32)> = PRIORITIES
        .iter()
        .map(|(r#type, priority)| (format!("{:?}", r#type), *priority))
        .collect();
    assert_eq!(ported, pinned);
}

#[test]
fn types_match_the_pinned_source() {
    let Some(source) = pinned_source("td/telegram/MessageEntity.h") else {
        return;
    };
    let pinned: Vec<&str> = between(&source, "enum class Type : int32 {", "}")
        .split(',')
        .map(str::trim)
        .collect();
    let ported: Vec<String> = PRIORITIES
        .iter()
        .map(|(r#type, _)| format!("{:?}", r#type))
        .chain([format!("{:?}", Type::Size)])
        .collect();
    assert_eq!(ported, pinned);
}

#[test]
fn type_names_match_the_pinned_source() {
    let Some(source) = pinned_source("td/telegram/MessageEntity.cpp") else {
        return;
    };
    // Each case reads as `case MessageEntity::Type::Mention:` then
    // `return string_builder << "Mention";`, and the default names no type.
    let switch = between(
        &source,
        "const MessageEntity::Type &message_entity_type) {",
        "\n}\n",
    );
    let (cases, default) = switch
        .split_once("default:")
        .unwrap_or_else(|| panic!("a switch without its default"));
    let mut pinned: Vec<(String, String)> = cases
        .split("case MessageEntity::Type::")
        .skip(1)
        .map(|case| {
            let (r#type, rest) = case
                .split_once(':')
                .unwrap_or_else(|| panic!("a case without its type: {case:?}"));
            (r#type.to_owned(), between(rest, "<< \"", "\"").to_owned())
        })
        .collect();
    pinned.push((
        format!("{:?}", Type::Size),
        between(default, "<< \"", "\"").to_owned(),
    ));
    pinned.sort();
    let mut ported: Vec<(String, String)> = PRIORITIES
        .iter()
        .map(|(r#type, _)| *r#type)
        .chain([Type::Size])
        .map(|r#type| (format!("{:?}", r#type), r#type.to_string()))
        .collect();
    ported.sort();
    assert_eq!(ported, pinned);
}

#[test]
fn get_formatted_text_object_gives_each_type_its_object() {
    let cases = vec![
        (
            "a mention",
            entity(Type::Mention, 0, 1),
            TextEntityType::TextEntityTypeMention,
        ),
        (
            "a hashtag",
            entity(Type::Hashtag, 0, 1),
            TextEntityType::TextEntityTypeHashtag,
        ),
        (
            "a bot command",
            entity(Type::BotCommand, 0, 1),
            TextEntityType::TextEntityTypeBotCommand,
        ),
        (
            "a URL",
            entity(Type::Url, 0, 1),
            TextEntityType::TextEntityTypeUrl,
        ),
        (
            "an email address",
            entity(Type::EmailAddress, 0, 1),
            TextEntityType::TextEntityTypeEmailAddress,
        ),
        (
            "bold",
            entity(Type::Bold, 0, 1),
            TextEntityType::TextEntityTypeBold,
        ),
        (
            "italic",
            entity(Type::Italic, 0, 1),
            TextEntityType::TextEntityTypeItalic,
        ),
        (
            "underline",
            entity(Type::Underline, 0, 1),
            TextEntityType::TextEntityTypeUnderline,
        ),
        (
            "strikethrough",
            entity(Type::Strikethrough, 0, 1),
            TextEntityType::TextEntityTypeStrikethrough,
        ),
        (
            "a block quote",
            entity(Type::BlockQuote, 0, 1),
            TextEntityType::TextEntityTypeBlockQuote,
        ),
        (
            "code",
            entity(Type::Code, 0, 1),
            TextEntityType::TextEntityTypeCode,
        ),
        (
            "pre",
            entity(Type::Pre, 0, 1),
            TextEntityType::TextEntityTypePre,
        ),
        (
            "pre with a language",
            MessageEntity::new(Type::PreCode, 0, 1, b"rust".to_vec()),
            TextEntityType::TextEntityTypePreCode {
                language: b"rust".to_vec(),
            },
        ),
        (
            "a text URL",
            MessageEntity::new(Type::TextUrl, 0, 1, b"https://example.com/".to_vec()),
            TextEntityType::TextEntityTypeTextUrl {
                url: b"https://example.com/".to_vec(),
            },
        ),
        (
            "a mention by ID",
            MessageEntity::with_user_id(0, 1, UserId::new(7)),
            TextEntityType::TextEntityTypeMentionName { user_id: 7 },
        ),
        (
            "a cashtag",
            entity(Type::Cashtag, 0, 1),
            TextEntityType::TextEntityTypeCashtag,
        ),
        (
            "a phone number",
            entity(Type::PhoneNumber, 0, 1),
            TextEntityType::TextEntityTypePhoneNumber,
        ),
        (
            "a bank card number",
            entity(Type::BankCardNumber, 0, 1),
            TextEntityType::TextEntityTypeBankCardNumber,
        ),
        (
            "a media timestamp",
            MessageEntity::with_media_timestamp(Type::MediaTimestamp, 0, 1, 30),
            TextEntityType::TextEntityTypeMediaTimestamp {
                media_timestamp: 30,
            },
        ),
        (
            "a spoiler",
            entity(Type::Spoiler, 0, 1),
            TextEntityType::TextEntityTypeSpoiler,
        ),
        (
            "a custom emoji",
            MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 0, 1, CustomEmojiId::new(5)),
            TextEntityType::TextEntityTypeCustomEmoji { custom_emoji_id: 5 },
        ),
        (
            "an expandable block quote",
            entity(Type::ExpandableBlockQuote, 0, 1),
            TextEntityType::TextEntityTypeExpandableBlockQuote,
        ),
        (
            "a date",
            MessageEntity::with_date(Type::FormattedDate, 0, 1, FormattedDate::new(12345, 1)),
            TextEntityType::TextEntityTypeDateTime {
                unix_time: 12345,
                formatting_type: Some(
                    td_api::DateTimeFormattingType::DateTimeFormattingTypeRelative,
                ),
            },
        ),
        (
            "a TON address",
            entity(Type::TonAddress, 0, 1),
            TextEntityType::TextEntityTypeTonAddress,
        ),
    ];
    for (case, entity, r#type) in cases {
        let text = FormattedText {
            text: b"a".to_vec(),
            entities: vec![entity],
        };
        assert_eq!(
            get_formatted_text_object(Some(&user_manager()), &text, false, i32::MAX),
            td_api::FormattedText {
                text: b"a".to_vec(),
                entities: vec![text_entity(r#type)],
            },
            "{case}"
        );
    }
}

#[test]
fn get_formatted_text_object_gives_a_mentions_user_without_a_user_manager() {
    let text = FormattedText {
        text: b"a".to_vec(),
        entities: vec![MessageEntity::with_user_id(0, 1, UserId::new(7))],
    };
    assert_eq!(
        get_formatted_text_object(None, &text, false, i32::MAX).entities,
        [text_entity(TextEntityType::TextEntityTypeMentionName {
            user_id: 7
        })]
    );
}

#[test]
fn get_formatted_text_object_skips_bot_commands_where_asked_and_media_timestamps_past_its_bound() {
    let text = FormattedText {
        text: b"/start 0:30".to_vec(),
        entities: vec![
            entity(Type::BotCommand, 0, 6),
            MessageEntity::with_media_timestamp(Type::MediaTimestamp, 7, 4, 30),
        ],
    };
    let cases: &[(&str, bool, i32, &[Type])] = &[
        (
            "neither skipped",
            false,
            30,
            &[Type::BotCommand, Type::MediaTimestamp],
        ),
        ("bot commands skipped", true, 30, &[Type::MediaTimestamp]),
        ("a timestamp past the bound", false, 29, &[Type::BotCommand]),
        ("no bound", false, -1, &[Type::BotCommand]),
    ];
    for (case, skip_bot_commands, max_media_timestamp, kept) in cases {
        let expected: Vec<_> = text
            .entities
            .iter()
            .filter(|entity| kept.contains(&entity.r#type))
            .map(|entity| Some(entity.get_text_entity_object(None)))
            .collect();
        assert_eq!(
            get_formatted_text_object(None, &text, *skip_bot_commands, *max_media_timestamp)
                .entities,
            expected,
            "{case}"
        );
    }
}

#[test]
fn remove_empty_entities_drops_each_entity_without_what_its_type_needs() {
    let text_url = |argument: &[u8]| MessageEntity::new(Type::TextUrl, 0, 1, argument.to_vec());
    let mention = |user_id| MessageEntity {
        user_id: UserId::new(user_id),
        ..entity(Type::MentionName, 0, 1)
    };
    let custom_emoji = |custom_emoji_id| MessageEntity {
        custom_emoji_id: CustomEmojiId::new(custom_emoji_id),
        ..entity(Type::CustomEmoji, 0, 1)
    };
    let date = |date| MessageEntity {
        date: FormattedDate::new(date, 0),
        ..entity(Type::FormattedDate, 0, 1)
    };
    let cases: Vec<(&str, MessageEntity, bool)> = vec![
        ("an entity of no length", entity(Type::Bold, 0, 0), false),
        ("a negative length", entity(Type::Bold, 0, -1), false),
        (
            "an entity that needs nothing",
            entity(Type::Bold, 0, 1),
            true,
        ),
        ("a link without its URL", text_url(b""), false),
        ("a link", text_url(b"t.me"), true),
        ("a mention of user 0", mention(0), false),
        ("a mention of user 1", mention(1), true),
        (
            "a mention of the last valid user",
            mention((1 << 40) - 1),
            true,
        ),
        (
            "a mention past the last valid user",
            mention(1 << 40),
            false,
        ),
        ("a custom emoji without its ID", custom_emoji(0), false),
        ("a custom emoji", custom_emoji(-5), true),
        ("a date at 0", date(0), false),
        ("a date", date(1), true),
    ];
    for (case, entity, kept) in cases {
        let mut entities = vec![entity];
        remove_empty_entities(&mut entities);
        assert_eq!(entities.len(), usize::from(kept), "{case}");
    }
}

#[test]
fn fix_formatted_text_refuses_malformed_input_with_upstreams_message() {
    type Case = (
        &'static str,
        &'static [u8],
        Vec<MessageEntity>,
        bool,
        &'static str,
    );

    let cases: &[Case] = &[
        (
            "invalid UTF-8 without entities",
            b"\xff",
            vec![],
            true,
            "Strings must be encoded in UTF-8",
        ),
        (
            "invalid UTF-8 with an entity",
            b"\xff",
            vec![entity(Type::Bold, 0, 1)],
            true,
            "Strings must be encoded in UTF-8",
        ),
        (
            "a negative offset",
            b"ab",
            vec![entity(Type::Bold, -1, 1)],
            true,
            "Receive an entity with incorrect offset -1",
        ),
        (
            "an offset past 1000000",
            b"ab",
            vec![entity(Type::Bold, 1_000_001, 1)],
            true,
            "Receive an entity with incorrect offset 1000001",
        ),
        (
            "a negative length",
            b"ab",
            vec![entity(Type::Bold, 0, -1)],
            true,
            "Receive an entity with incorrect length -1",
        ),
        (
            "a length past 1000000",
            b"ab",
            vec![entity(Type::Bold, 0, 1_000_001)],
            true,
            "Receive an entity with incorrect length 1000001",
        ),
        (
            "an end inside a surrogate pair",
            "\u{1f600}".as_bytes(),
            vec![entity(Type::Bold, 0, 1)],
            true,
            "Entity beginning at UTF-16 offset 0 ends in a middle of a UTF-16 symbol at byte \
             offset 4",
        ),
        (
            "a start inside a surrogate pair",
            "\u{1f600}a".as_bytes(),
            vec![entity(Type::Bold, 1, 1)],
            true,
            "Entity begins in a middle of a UTF-16 symbol at byte offset 4",
        ),
        (
            "a start past the text",
            b"ab",
            vec![entity(Type::Bold, 5, 1)],
            true,
            "Entity begins after the end of the text at UTF-16 offset 5",
        ),
        (
            "an end past the text",
            b"ab",
            vec![entity(Type::Bold, 1, 4)],
            true,
            "Entity beginning at UTF-16 offset 1 ends after the end of the text at UTF-16 \
             offset 5",
        ),
        (
            "spaces alone",
            b"  ",
            vec![],
            false,
            "Text must be non-empty",
        ),
        (
            "an empty character alone",
            "\u{200b}".as_bytes(),
            vec![],
            false,
            "Text must be non-empty",
        ),
    ];
    for (case, text, entities, allow_empty, message) in cases {
        let mut text = text.to_vec();
        let mut entities = entities.clone();
        let status = fix_formatted_text(
            &mut text,
            &mut entities,
            *allow_empty,
            false,
            true,
            true,
            true,
            false,
            None,
            &mut Recorder::default(),
        )
        .expect_err(case);
        assert_eq!(
            (status.code(), status.message()),
            (400, message.as_bytes()),
            "{case}"
        );
    }
}

#[test]
fn fix_formatted_text_cuts_a_text_past_35000_bytes_before_its_character_and_entities() {
    let mut text = [&[b'a'; 34999][..], "\u{e9}".as_bytes()].concat();
    let mut entities = vec![entity(Type::Bold, 0, 10), entity(Type::Italic, 34990, 10)];
    fix_formatted_text(
        &mut text,
        &mut entities,
        true,
        false,
        true,
        true,
        true,
        true,
        None,
        &mut Recorder::default(),
    )
    .expect("a text that the cut fixes");
    assert!(text == [b'a'; 34999], "{} bytes", text.len());
    assert_eq!(entities, [entity(Type::Bold, 0, 10)]);
}

#[test]
fn fix_formatted_text_counts_the_bytes_that_trimming_the_start_drops() {
    let cases: &[(&str, &[u8], i32)] = &[
        ("spaces and a line feed", b" \n ab", 3),
        ("no space at the start", b"ab ", 0),
    ];
    for (case, text, expected) in cases {
        let mut text = text.to_vec();
        let mut entities = Vec::new();
        let mut ltrim_count = -1;
        fix_formatted_text(
            &mut text,
            &mut entities,
            true,
            false,
            true,
            true,
            true,
            false,
            Some(&mut ltrim_count),
            &mut Recorder::default(),
        )
        .expect(case);
        assert_eq!(ltrim_count, *expected, "{case}");
    }
}

#[test]
fn fix_formatted_text_keeps_an_empty_text_with_its_entities_where_empty_strings_are_allowed() {
    let empty = "\u{200b}".as_bytes();
    let cases: &[(&str, bool, &[u8], Vec<MessageEntity>)] = &[
        (
            "empty strings allowed",
            true,
            empty,
            vec![entity(Type::Bold, 0, 1)],
        ),
        ("empty strings refused", false, b"", vec![]),
    ];
    for (case, allow_empty_string, expected_text, expected_entities) in cases {
        let mut text = empty.to_vec();
        let mut entities = vec![entity(Type::Bold, 0, 1)];
        fix_formatted_text(
            &mut text,
            &mut entities,
            true,
            *allow_empty_string,
            true,
            true,
            true,
            false,
            None,
            &mut Recorder::default(),
        )
        .expect(case);
        assert_eq!(text, *expected_text, "{case}");
        assert_eq!(entities, *expected_entities, "{case}");
    }
}

#[test]
fn merge_new_entities_adds_each_new_entity_that_fits_among_the_entities() {
    type Case = (
        &'static str,
        Vec<MessageEntity>,
        Vec<MessageEntity>,
        Vec<MessageEntity>,
    );

    let cases: Vec<Case> = vec![
        // These are upstream's own checks, with the new entities as
        // find_entities() would find them, and the entities upstream expects.
        (
            "mentions inside an italic",
            vec![entity(Type::Italic, 0, 13)],
            vec![entity(Type::Mention, 0, 6), entity(Type::Mention, 7, 6)],
            vec![
                entity(Type::Mention, 0, 6),
                entity(Type::Italic, 0, 6),
                entity(Type::Italic, 6, 1),
                entity(Type::Mention, 7, 6),
                entity(Type::Italic, 7, 6),
            ],
        ),
        (
            "a URL that a pre entity overlaps",
            vec![entity(Type::Pre, 0, 3)],
            vec![entity(Type::Url, 0, 11)],
            vec![entity(Type::Pre, 0, 3)],
        ),
        (
            "a URL inside a blockquote",
            vec![entity(Type::BlockQuote, 0, 11)],
            vec![entity(Type::Url, 0, 11)],
            vec![entity(Type::BlockQuote, 0, 11), entity(Type::Url, 0, 11)],
        ),
        (
            "a URL that leaves a blockquote",
            vec![entity(Type::BlockQuote, 0, 3)],
            vec![entity(Type::Url, 0, 11)],
            vec![entity(Type::BlockQuote, 0, 3)],
        ),
        (
            "a URL around an italic",
            vec![entity(Type::Italic, 0, 3)],
            vec![entity(Type::Url, 0, 11)],
            vec![entity(Type::Url, 0, 11), entity(Type::Italic, 0, 3)],
        ),
        (
            "a URL inside an italic",
            vec![entity(Type::Italic, 0, 13)],
            vec![entity(Type::Url, 2, 11)],
            vec![
                entity(Type::Italic, 0, 2),
                entity(Type::Url, 2, 11),
                entity(Type::Italic, 2, 11),
            ],
        ),
        // These cover the merge's other branches, which no check of upstream
        // reaches.
        (
            "URLs before and after a pre entity",
            vec![entity(Type::Pre, 5, 2)],
            vec![entity(Type::Url, 0, 3), entity(Type::Url, 10, 3)],
            vec![
                entity(Type::Url, 0, 3),
                entity(Type::Pre, 5, 2),
                entity(Type::Url, 10, 3),
            ],
        ),
        (
            "no entity",
            vec![],
            vec![entity(Type::Url, 0, 3)],
            vec![entity(Type::Url, 0, 3)],
        ),
    ];
    for (case, entities, new_entities, expected) in cases {
        let mut merged = entities;
        merge_new_entities(&mut merged, new_entities, &mut Recorder::default());
        assert_eq!(merged, expected, "{case}");
    }
}

fn text_url(offset: i32, length: i32, url: &[u8]) -> MessageEntity {
    MessageEntity::new(Type::TextUrl, offset, length, url.to_vec())
}

type Parser = fn(&mut Vec<u8>, &mut Recorder) -> Result<Vec<MessageEntity>>;

fn parse(parser: Parser, text: &[u8]) -> (Vec<u8>, Vec<MessageEntity>, Recorder) {
    let mut parsed = text.to_vec();
    let mut recorder = Recorder::default();
    let entities = parser(&mut parsed, &mut recorder)
        .unwrap_or_else(|err| panic!("{:?}: {err:?}", text.escape_ascii().to_string()));
    (parsed, entities, recorder)
}

#[test]
fn parse_markdown_reads_each_entity_escape_and_link() {
    type Case = (
        &'static str,
        &'static [u8],
        &'static [u8],
        Vec<MessageEntity>,
    );

    let cases: &[Case] = &[
        ("empty input", b"", b"", vec![]),
        ("plain text", b"plain text", b"plain text", vec![]),
        (
            "each escaped marker, and a backslash before anything else",
            b"\\_\\*\\`\\[ \\a",
            b"_*`[ \\a",
            vec![],
        ),
        (
            "italic, bold, and code",
            b"_i_ *b* `c`",
            b"i b c",
            vec![
                entity(Type::Italic, 0, 1),
                entity(Type::Bold, 2, 1),
                entity(Type::Code, 4, 1),
            ],
        ),
        (
            "markers inside an entity, which nest nothing",
            b"*_a_*",
            b"_a_",
            vec![entity(Type::Bold, 0, 3)],
        ),
        (
            "a link with its own URL",
            b"[x](telegram.org)",
            b"x",
            vec![text_url(0, 1, b"http://telegram.org/")],
        ),
        (
            "a link to a user",
            b"[x](tg://user?id=123)",
            b"x",
            vec![MessageEntity::with_user_id(0, 1, UserId::new(123))],
        ),
        ("a link to no valid URL", b"[x](as)", b"x", vec![]),
        ("brackets inside a link's text", b"[[a]", b"[a", vec![]),
        (
            "an empty link, whose URL then stays text",
            b"[](telegram.org)",
            b"(telegram.org)",
            vec![],
        ),
        (
            "a pre block's language",
            b"```python\ncode```",
            b"code",
            vec![MessageEntity::new(Type::PreCode, 0, 4, b"python".to_vec())],
        ),
        (
            "a pre block's language ending at a space, which the block keeps",
            b"```python code```",
            b" code",
            vec![MessageEntity::new(Type::PreCode, 0, 5, b"python".to_vec())],
        ),
        (
            "a pre block skipping one line end of two kinds",
            b"```\r\ncode```",
            b"code",
            vec![entity(Type::Pre, 0, 4)],
        ),
        (
            "a pre block keeping a second line end of one kind",
            b"```\n\ncode```",
            b"\ncode",
            vec![entity(Type::Pre, 0, 5)],
        ),
        (
            "astral characters",
            "😀*😀*".as_bytes(),
            "😀😀".as_bytes(),
            vec![entity(Type::Bold, 2, 2)],
        ),
        (
            "combining characters",
            "➡️*➡️*".as_bytes(),
            "➡️➡️".as_bytes(),
            vec![entity(Type::Bold, 2, 2)],
        ),
        ("a backslash as the last byte", b"a\\", b"a\\", vec![]),
    ];
    for (case, text, expected_text, expected_entities) in cases {
        let (parsed, entities, _) = parse(parse_markdown, text);
        assert_eq!(
            (parsed.as_slice(), &entities),
            (*expected_text, expected_entities),
            "{case}"
        );
    }
}

#[test]
fn parse_markdown_reads_a_link_without_its_url_from_the_rewritten_text() {
    type Case = (
        &'static str,
        &'static [u8],
        &'static [u8],
        Vec<MessageEntity>,
    );

    let cases: &[Case] = &[
        (
            "a link at the start",
            b"[telegram.org]",
            b"telegram.org",
            vec![text_url(0, 12, b"http://elegram.orgg/")],
        ),
        (
            "a link after an escape",
            b"\\_x [telegram.org]",
            b"_x telegram.org",
            vec![text_url(3, 12, b"http://legram.orgrg/")],
        ),
        (
            "a link after a bold entity",
            b"*b* [telegram.org]",
            b"b telegram.org",
            vec![
                entity(Type::Bold, 0, 1),
                text_url(2, 12, b"http://egram.orgorg/"),
            ],
        ),
    ];
    for (case, text, expected_text, expected_entities) in cases {
        let (parsed, entities, _) = parse(parse_markdown, text);
        assert_eq!(
            (parsed.as_slice(), &entities),
            (*expected_text, expected_entities),
            "{case}"
        );
    }
}

#[test]
fn parse_markdown_refuses_an_entity_without_its_end() {
    let cases: &[(&str, &[u8], &str)] = &[
        ("a bold entity", b"*bold", "0"),
        ("code after text", b"ab `c", "3"),
        ("a marker as the last byte", b"a`", "1"),
        ("a pre block's markers as the last bytes", b"a```", "1"),
    ];
    for (case, text, offset) in cases {
        let mut text = text.to_vec();
        let err = parse_markdown(&mut text, &mut Recorder::default()).expect_err(case);
        assert_eq!(
            (err.code(), err.message()),
            (
                400,
                format!("Can't find end of the entity starting at byte offset {offset}").as_bytes()
            ),
            "{case}"
        );
    }
}

#[test]
fn each_parser_keeps_invalid_utf8_counting_each_first_code_unit() {
    let cases: &[(&str, Parser, &[u8], Type)] = &[
        ("Markdown", parse_markdown, b"\xff_\xfe_", Type::Italic),
        ("MarkdownV2", parse_markdown_v2, b"\xff*\xfe*", Type::Bold),
        ("HTML", parse_html, b"\xff<u>\xfe</u>", Type::Underline),
    ];
    for (case, parser, text, r#type) in cases {
        let (parsed, entities, _) = parse(*parser, text);
        assert_eq!(
            (parsed.as_slice(), entities),
            (b"\xff\xfe".as_slice(), vec![entity(*r#type, 2, 2)]),
            "{case}"
        );
    }
}

#[test]
fn parse_markdown_v2_refuses_a_custom_emoji_or_a_date_past_its_limits() {
    let accepted: &[(&str, &[u8], MessageEntity)] = &[
        (
            "a custom emoji of ID 1",
            b"![a](tg://emoji?id=1)",
            MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 0, 1, CustomEmojiId::new(1)),
        ),
        (
            "a custom emoji of the greatest ID",
            b"![a](tg://emoji?id=9223372036854775807)",
            MessageEntity::with_custom_emoji_id(
                Type::CustomEmoji,
                0,
                1,
                CustomEmojiId::new(i64::MAX),
            ),
        ),
        (
            "a date a second past the epoch",
            b"![a](tg://time?unix=1)",
            MessageEntity::with_date(Type::FormattedDate, 0, 1, FormattedDate::new(1, 0)),
        ),
        (
            "the latest date",
            b"![a](tg://time?unix=2147483647)",
            MessageEntity::with_date(Type::FormattedDate, 0, 1, FormattedDate::new(i32::MAX, 0)),
        ),
    ];
    for (case, text, expected) in accepted {
        let (parsed, entities, _) = parse(parse_markdown_v2, text);
        assert_eq!(
            (parsed.as_slice(), entities),
            (b"a".as_slice(), vec![expected.clone()]),
            "{case}"
        );
    }

    let refused: &[(&str, &[u8])] = &[
        ("a custom emoji of ID 0", b"![a](tg://emoji?id=0)"),
        (
            "a custom emoji of an ID past 64 bits",
            b"![a](tg://emoji?id=9223372036854775808)",
        ),
        ("a date at the epoch", b"![a](tg://time?unix=0)"),
        ("a date before the epoch", b"![a](tg://time?unix=-1)"),
        ("a date past 32 bits", b"![a](tg://time?unix=2147483648)"),
    ];
    for (case, text) in refused {
        let mut text = text.to_vec();
        let err = parse_markdown_v2(&mut text, &mut Recorder::default()).expect_err(case);
        assert_eq!(
            (err.code(), err.message()),
            (
                400,
                b"Invalid tg://emoji or tg://time URL specified".as_slice()
            ),
            "{case}"
        );
    }
}

#[test]
fn parse_markdown_v2_reads_styles_nested_to_the_servers_cap() {
    let kinds = [
        (b'*', Type::Bold),
        (b'_', Type::Italic),
        (b'~', Type::Strikethrough),
    ];
    let depth = 32_768 / 3;
    let levels: Vec<(u8, Type)> = (0..depth).map(|level| kinds[level % 3]).collect();
    let mut text: Vec<u8> = levels
        .iter()
        .flat_map(|&(marker, _)| [marker, b'a'])
        .collect();
    text.extend(levels.iter().rev().map(|&(marker, _)| marker));

    let (parsed, entities, _) = parse(parse_markdown_v2, &text);
    assert_eq!(parsed, vec![b'a'; depth]);
    let length = i32::try_from(depth).expect("a depth under the cap");
    let expected: Vec<MessageEntity> = (0..length)
        .zip(&levels)
        .map(|(level, &(_, r#type))| entity(r#type, level, length - level))
        .collect();
    assert_eq!(entities, expected);
}

#[test]
fn parse_html_decodes_a_character_reference_within_its_limits_alone() {
    type Case = (
        &'static str,
        &'static [u8],
        &'static [u8],
        Vec<MessageEntity>,
    );

    let cases: &[Case] = &[
        (
            "the greatest code it decodes, in nine bytes",
            b"&#1114110;",
            "\u{10fffe}".as_bytes(),
            vec![],
        ),
        (
            "the same code in ten bytes, kept as text",
            b"&#01114110;",
            b"&#01114110;",
            vec![],
        ),
        (
            "the last code point, kept as text",
            b"&#1114111;",
            b"&#1114111;",
            vec![],
        ),
        ("code 0, kept as text", b"&#0;", b"&#0;", vec![]),
        (
            "decimal digits past 32 bits, kept as text",
            b"&#9999999999999999999999999999999999999999;",
            b"&#9999999999999999999999999999999999999999;",
            vec![],
        ),
        (
            "hexadecimal digits past 32 bits, kept as text",
            b"&#xffffffffffffffffffffffffffffffffffffffff;",
            b"&#xffffffffffffffffffffffffffffffffffffffff;",
            vec![],
        ),
        (
            "a named reference in capitals, kept as text",
            b"&LT;",
            b"&LT;",
            vec![],
        ),
        ("an ampersand as the last byte", b"a&", b"a&", vec![]),
        (
            "an ampersand in an attribute's value that starts no reference",
            b"<a href=\"http://t.me/?a=1&b=2\">x</a>",
            b"x",
            vec![text_url(0, 1, b"http://t.me/?a=1&b=2")],
        ),
        ("a number sign as the last byte", b"&#", b"&#", vec![]),
        (
            "a character past U+FFFF, which takes a surrogate pair",
            b"&#x1F600;<b>a</b>",
            "😀a".as_bytes(),
            vec![entity(Type::Bold, 2, 1)],
        ),
    ];
    for (case, text, expected_text, expected_entities) in cases {
        let (parsed, entities, _) = parse(parse_html, text);
        assert_eq!(
            (parsed.as_slice(), &entities),
            (*expected_text, expected_entities),
            "{case}"
        );
    }
}

#[test]
fn parse_html_checks_utf8_again_only_after_decoding_a_surrogate_in_the_text() {
    type Case = (
        &'static str,
        &'static [u8],
        &'static [u8],
        Vec<MessageEntity>,
    );

    let accepted: &[Case] = &[
        (
            "invalid UTF-8 beside a decoded character",
            b"\xff&amp;",
            b"\xff&",
            vec![],
        ),
        (
            "a surrogate decoded in an attribute's value",
            b"<pre><code class=\"language-&#xd800;\">a</code></pre>",
            b"a",
            vec![MessageEntity::new(
                Type::PreCode,
                0,
                1,
                b"\xed\xa0\x80".to_vec(),
            )],
        ),
    ];
    for (case, text, expected_text, expected_entities) in accepted {
        let (parsed, entities, _) = parse(parse_html, text);
        assert_eq!(
            (parsed.as_slice(), &entities),
            (*expected_text, expected_entities),
            "{case}"
        );
    }

    let mut text = b"&#xd83d;&#xde00;".to_vec();
    let err = parse_html(&mut text, &mut Recorder::default()).expect_err("a surrogate pair");
    assert_eq!(
        (err.code(), err.message()),
        (
            400,
            b"Text contains invalid Unicode characters after decoding HTML entities, check \
              for unmatched surrogate code units"
                .as_slice()
        )
    );
}

#[test]
fn parse_html_reads_a_nul_byte_inside_a_tag_as_the_texts_end() {
    let (parsed, entities, _) = parse(parse_html, b"a\0<b>b</b>");
    assert_eq!(
        (parsed.as_slice(), entities),
        (b"a\0b".as_slice(), vec![entity(Type::Bold, 2, 1)])
    );

    let refused: &[(&str, &[u8], &str)] = &[
        (
            "a start tag's name",
            b"<b\0>a</b>",
            "Unclosed start tag at byte offset 0",
        ),
        (
            "an attribute's name",
            b"<i a\0>b</i>",
            "Unclosed start tag \"i\" at byte offset 0",
        ),
        (
            "an attribute's value",
            b"<a href=\"x\0y\">a</a>",
            "Unclosed start tag at byte offset 0",
        ),
        (
            "an end tag",
            b"<b>a</b\0>",
            "Unclosed end tag at byte offset 4",
        ),
    ];
    for (case, text, message) in refused {
        let mut text = text.to_vec();
        let err = parse_html(&mut text, &mut Recorder::default()).expect_err(case);
        assert_eq!(
            (err.code(), err.message()),
            (400, message.as_bytes()),
            "{case}"
        );
    }
}

#[test]
fn parse_html_folds_the_case_of_tag_names_and_unquoted_values_alone() {
    type Case = (
        &'static str,
        &'static [u8],
        &'static [u8],
        Vec<MessageEntity>,
    );

    let accepted: &[Case] = &[
        (
            "a tag's name in capitals",
            b"<B>a</B>",
            b"a",
            vec![entity(Type::Bold, 0, 1)],
        ),
        (
            "a class in capitals without quotes",
            b"<span class=TG-SPOILER>a</span>",
            b"a",
            vec![entity(Type::Spoiler, 0, 1)],
        ),
        (
            "a format in capitals without quotes",
            b"<tg-time unix=1 format=T>a</tg-time>",
            b"a",
            vec![MessageEntity::with_date(
                Type::FormattedDate,
                0,
                1,
                FormattedDate::new(1, 2),
            )],
        ),
        (
            "a format in capitals in quotes",
            b"<tg-time unix=1 format=\"T\">a</tg-time>",
            b"a",
            vec![MessageEntity::with_date(
                Type::FormattedDate,
                0,
                1,
                FormattedDate::new(1, 4),
            )],
        ),
        (
            "an attribute's name in capitals, which a link ignores",
            b"<a HREF=t.me>telegram.org</a>",
            b"telegram.org",
            vec![text_url(0, 12, b"http://telegram.org/")],
        ),
        (
            "expandable in capitals, which a quote ignores",
            b"<blockquote EXPANDABLE>a</blockquote>",
            b"a",
            vec![entity(Type::BlockQuote, 0, 1)],
        ),
    ];
    for (case, text, expected_text, expected_entities) in accepted {
        let (parsed, entities, _) = parse(parse_html, text);
        assert_eq!(
            (parsed.as_slice(), &entities),
            (*expected_text, expected_entities),
            "{case}"
        );
    }

    let refused: &[(&str, &[u8], &[u8])] = &[
        (
            "a class in capitals in quotes",
            b"<span class=\"TG-SPOILER\">a</span>",
            b"Tag \"span\" must have class \"tg-spoiler\" at byte offset 0",
        ),
        (
            "a tag's name past ASCII, quoted as it is",
            "<É>a</É>".as_bytes(),
            "Unsupported start tag \"É\" at byte offset 0".as_bytes(),
        ),
    ];
    for (case, text, message) in refused {
        let mut text = text.to_vec();
        let err = parse_html(&mut text, &mut Recorder::default()).expect_err(case);
        assert_eq!((err.code(), err.message()), (400, *message), "{case}");
    }
}

#[test]
fn parse_html_refuses_a_custom_emoji_and_drops_a_date_past_its_limits() {
    let accepted: &[(&str, &[u8], Vec<MessageEntity>)] = &[
        (
            "a custom emoji of ID 1",
            b"<tg-emoji emoji-id=1>a</tg-emoji>",
            vec![MessageEntity::with_custom_emoji_id(
                Type::CustomEmoji,
                0,
                1,
                CustomEmojiId::new(1),
            )],
        ),
        (
            "a custom emoji of the greatest ID",
            b"<tg-emoji emoji-id=9223372036854775807>a</tg-emoji>",
            vec![MessageEntity::with_custom_emoji_id(
                Type::CustomEmoji,
                0,
                1,
                CustomEmojiId::new(i64::MAX),
            )],
        ),
        (
            "a custom emoji of a negative ID",
            b"<tg-emoji emoji-id=-1>a</tg-emoji>",
            vec![MessageEntity::with_custom_emoji_id(
                Type::CustomEmoji,
                0,
                1,
                CustomEmojiId::new(-1),
            )],
        ),
        (
            "a date a second past the epoch",
            b"<tg-time unix=1>a</tg-time>",
            vec![MessageEntity::with_date(
                Type::FormattedDate,
                0,
                1,
                FormattedDate::new(1, 0),
            )],
        ),
        (
            "the latest date",
            b"<tg-time unix=2147483647>a</tg-time>",
            vec![MessageEntity::with_date(
                Type::FormattedDate,
                0,
                1,
                FormattedDate::new(i32::MAX, 0),
            )],
        ),
        (
            "a date that wraps past 32 bits to a second past the epoch",
            b"<tg-time unix=4294967297>a</tg-time>",
            vec![MessageEntity::with_date(
                Type::FormattedDate,
                0,
                1,
                FormattedDate::new(1, 0),
            )],
        ),
        (
            "a date at the epoch, which keeps no entity",
            b"<tg-time unix=0>a</tg-time>",
            vec![],
        ),
        (
            "a date before the epoch",
            b"<tg-time unix=-1>a</tg-time>",
            vec![],
        ),
        (
            "a date that wraps past 32 bits below the epoch",
            b"<tg-time unix=2147483648>a</tg-time>",
            vec![],
        ),
        ("a date without its time", b"<tg-time>a</tg-time>", vec![]),
    ];
    for (case, text, expected) in accepted {
        let (parsed, entities, _) = parse(parse_html, text);
        assert_eq!(
            (parsed.as_slice(), &entities),
            (b"a".as_slice(), expected),
            "{case}"
        );
    }

    let refused: &[(&str, &[u8], &str)] = &[
        (
            "a custom emoji of ID 0",
            b"<tg-emoji emoji-id=0>a</tg-emoji>",
            "Invalid custom emoji identifier specified",
        ),
        (
            "a custom emoji of an ID past 64 bits",
            b"<tg-emoji emoji-id=9223372036854775808>a</tg-emoji>",
            "Invalid custom emoji identifier specified",
        ),
        (
            "a custom emoji without its ID",
            b"<tg-emoji>a</tg-emoji>",
            "Invalid custom emoji identifier specified",
        ),
        (
            "an invalid format, even where no date keeps an entity",
            b"<tg-time format=x>a</tg-time>",
            "Invalid date format used",
        ),
    ];
    for (case, text, message) in refused {
        let mut text = text.to_vec();
        let err = parse_html(&mut text, &mut Recorder::default()).expect_err(case);
        assert_eq!(
            (err.code(), err.message()),
            (400, message.as_bytes()),
            "{case}"
        );
    }
}

#[test]
fn parse_html_checks_no_custom_emoji_or_date_of_an_empty_element() {
    let cases: &[(&str, &[u8])] = &[
        (
            "a custom emoji of ID 0",
            b"<tg-emoji emoji-id=0></tg-emoji>",
        ),
        (
            "a date of an invalid format",
            b"<tg-time unix=1 format=x></tg-time>",
        ),
    ];
    for (case, text) in cases {
        let (parsed, entities, _) = parse(parse_html, text);
        assert_eq!(
            (parsed.as_slice(), entities),
            (b"".as_slice(), vec![]),
            "{case}"
        );
    }
}

#[test]
fn parse_html_reads_a_link_to_a_user_as_a_mention() {
    let (parsed, entities, _) = parse(parse_html, b"<a href=\"tg://user?id=123\">a</a>");
    assert_eq!(
        (parsed.as_slice(), entities),
        (
            b"a".as_slice(),
            vec![MessageEntity::with_user_id(0, 1, UserId::new(123))]
        )
    );
}

#[test]
fn parse_html_reads_styles_nested_to_the_servers_cap() {
    let kinds = [
        (b'b', Type::Bold),
        (b'i', Type::Italic),
        (b's', Type::Strikethrough),
    ];
    let depth = 32_768 / b"<b>a</>".len();
    let levels: Vec<(u8, Type)> = (0..depth).map(|level| kinds[level % 3]).collect();
    let mut text: Vec<u8> = levels
        .iter()
        .flat_map(|&(tag, _)| [b'<', tag, b'>', b'a'])
        .collect();
    text.extend(b"</>".repeat(depth));

    let (parsed, entities, _) = parse(parse_html, &text);
    assert_eq!(parsed, vec![b'a'; depth]);
    let length = i32::try_from(depth).expect("a depth under the cap");
    let expected: Vec<MessageEntity> = (0..length)
        .zip(&levels)
        .map(|(level, &(_, r#type))| entity(r#type, level, length - level))
        .collect();
    assert_eq!(entities, expected);
}

#[test]
fn markdown_v2_and_html_copy_a_links_text_at_each_level_it_nests() {
    // At the cap this shape is the slowest, so the test stops at a depth a
    // debug build runs at once.
    let depth = 256;
    let cases: &[(&str, Parser, Vec<u8>)] = &[
        (
            "MarkdownV2",
            parse_markdown_v2,
            [vec![b'['; depth], b"a\\.b".to_vec(), vec![b']'; depth]].concat(),
        ),
        (
            "HTML",
            parse_html,
            [b"<a>".repeat(depth), b"a.b".to_vec(), b"</a>".repeat(depth)].concat(),
        ),
    ];
    for (case, parser, text) in cases {
        let (parsed, entities, recorder) = parse(*parser, text);
        assert_eq!(parsed, b"a.b", "{case}");
        assert_eq!(
            entities,
            vec![text_url(0, 3, b"http://a.b/"); depth],
            "{case}"
        );
        assert!(recorder.events().is_empty(), "{case}");
    }
}

#[test]
fn markdown_v2_and_html_raise_a_tie_where_they_sort_two_links_over_one_text() {
    // The bold entity closes last, so the parse sorts its entities, which it
    // skips where they are already in order; the inner link closes first, and
    // the sort keeps tied entities in that order.
    type Case = (
        &'static str,
        Parser,
        &'static [u8],
        &'static [u8],
        &'static [u8],
    );

    let cases: &[Case] = &[
        (
            "MarkdownV2",
            parse_markdown_v2,
            b"*a[[b](http://x.y)](http://z.w)*",
            b"http://x.y/",
            b"http://z.w/",
        ),
        (
            "HTML",
            parse_html,
            b"<b>a<a href=\"http://x.y\"><a href=\"http://z.w\">b</a></a></b>",
            b"http://z.w/",
            b"http://x.y/",
        ),
    ];
    for (case, parser, text, inner, outer) in cases {
        let (parsed, entities, recorder) = parse(*parser, text);
        assert_eq!(parsed, b"ab", "{case}");
        assert_eq!(
            entities,
            vec![
                entity(Type::Bold, 0, 2),
                text_url(1, 1, inner),
                text_url(1, 1, outer),
            ],
            "{case}"
        );
        assert!(recorder.events() == [Event::TieOrder], "{case}");
    }
}

#[test]
fn each_parser_raises_a_disputed_ipv6_host_and_drops_its_link() {
    let cases: &[(&str, Parser, &[u8])] = &[
        ("Markdown", parse_markdown, b"[a](http://[::1%lo0]/)"),
        ("MarkdownV2", parse_markdown_v2, b"[a](http://[::1%lo0]/)"),
        ("HTML", parse_html, b"<a href=\"http://[::1%lo0]/\">a</a>"),
    ];
    for (case, parser, text) in cases {
        let (parsed, entities, recorder) = parse(*parser, text);
        assert_eq!(
            (parsed.as_slice(), entities),
            (b"a".as_slice(), vec![]),
            "{case}"
        );
        assert!(recorder.events() == [Event::Ipv6Host], "{case}");
    }
}

fn text_entity(r#type: TextEntityType) -> Option<td_api::TextEntity> {
    Some(td_api::TextEntity {
        offset: 0,
        length: 1,
        r#type: Some(r#type),
    })
}

fn user_manager() -> UserManager {
    UserManager {
        my_id: UserId::new(42),
    }
}

#[test]
fn get_message_entities_converts_each_type_a_bot_sets() {
    let cases = vec![
        (
            "bold",
            TextEntityType::TextEntityTypeBold,
            entity(Type::Bold, 0, 1),
        ),
        (
            "italic",
            TextEntityType::TextEntityTypeItalic,
            entity(Type::Italic, 0, 1),
        ),
        (
            "underline",
            TextEntityType::TextEntityTypeUnderline,
            entity(Type::Underline, 0, 1),
        ),
        (
            "strikethrough",
            TextEntityType::TextEntityTypeStrikethrough,
            entity(Type::Strikethrough, 0, 1),
        ),
        (
            "a spoiler",
            TextEntityType::TextEntityTypeSpoiler,
            entity(Type::Spoiler, 0, 1),
        ),
        (
            "a block quote",
            TextEntityType::TextEntityTypeBlockQuote,
            entity(Type::BlockQuote, 0, 1),
        ),
        (
            "an expandable block quote",
            TextEntityType::TextEntityTypeExpandableBlockQuote,
            entity(Type::ExpandableBlockQuote, 0, 1),
        ),
        (
            "code",
            TextEntityType::TextEntityTypeCode,
            entity(Type::Code, 0, 1),
        ),
        (
            "pre",
            TextEntityType::TextEntityTypePre,
            entity(Type::Pre, 0, 1),
        ),
        (
            "pre with a language",
            TextEntityType::TextEntityTypePreCode {
                language: b"rust".to_vec(),
            },
            MessageEntity::new(Type::PreCode, 0, 1, b"rust".to_vec()),
        ),
        (
            "a text URL, checked",
            TextEntityType::TextEntityTypeTextUrl {
                url: b"https://example.com".to_vec(),
            },
            MessageEntity::new(Type::TextUrl, 0, 1, b"https://example.com/".to_vec()),
        ),
        (
            "a link to a user",
            TextEntityType::TextEntityTypeTextUrl {
                url: b"tg://user?id=7".to_vec(),
            },
            MessageEntity::with_user_id(0, 1, UserId::new(7)),
        ),
        (
            "a link to an invalid user, which stays a link",
            TextEntityType::TextEntityTypeTextUrl {
                url: b"tg://user?id=0".to_vec(),
            },
            MessageEntity::new(Type::TextUrl, 0, 1, b"tg://user?id=0".to_vec()),
        ),
        (
            "a mention by ID",
            TextEntityType::TextEntityTypeMentionName { user_id: 7 },
            MessageEntity::with_user_id(0, 1, UserId::new(7)),
        ),
        (
            "a custom emoji",
            TextEntityType::TextEntityTypeCustomEmoji { custom_emoji_id: 5 },
            MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 0, 1, CustomEmojiId::new(5)),
        ),
    ];
    for (case, r#type, expected) in cases {
        let entities = get_message_entities(
            Some(&user_manager()),
            vec![text_entity(r#type)],
            false,
            &mut Recorder::default(),
        )
        .expect(case);
        assert_eq!(entities, [expected], "{case}");
    }
}

#[test]
fn get_message_entities_drops_each_type_a_bot_cannot_set_unless_all_are_allowed() {
    let cases = || {
        vec![
            (
                "a mention",
                TextEntityType::TextEntityTypeMention,
                entity(Type::Mention, 0, 1),
            ),
            (
                "a hashtag",
                TextEntityType::TextEntityTypeHashtag,
                entity(Type::Hashtag, 0, 1),
            ),
            (
                "a cashtag",
                TextEntityType::TextEntityTypeCashtag,
                entity(Type::Cashtag, 0, 1),
            ),
            (
                "a bot command",
                TextEntityType::TextEntityTypeBotCommand,
                entity(Type::BotCommand, 0, 1),
            ),
            (
                "a URL",
                TextEntityType::TextEntityTypeUrl,
                entity(Type::Url, 0, 1),
            ),
            (
                "an email address",
                TextEntityType::TextEntityTypeEmailAddress,
                entity(Type::EmailAddress, 0, 1),
            ),
            (
                "a phone number",
                TextEntityType::TextEntityTypePhoneNumber,
                entity(Type::PhoneNumber, 0, 1),
            ),
            (
                "a bank card number",
                TextEntityType::TextEntityTypeBankCardNumber,
                entity(Type::BankCardNumber, 0, 1),
            ),
            (
                "a TON address",
                TextEntityType::TextEntityTypeTonAddress,
                entity(Type::TonAddress, 0, 1),
            ),
            (
                "a media timestamp",
                TextEntityType::TextEntityTypeMediaTimestamp { media_timestamp: 5 },
                MessageEntity::with_media_timestamp(Type::MediaTimestamp, 0, 1, 5),
            ),
        ]
    };
    for (case, r#type, _) in cases() {
        let entities = get_message_entities(
            None,
            vec![text_entity(r#type)],
            false,
            &mut Recorder::default(),
        )
        .expect(case);
        assert!(entities.is_empty(), "{case}");
    }
    for (case, r#type, expected) in cases() {
        let entities = get_message_entities(
            None,
            vec![text_entity(r#type)],
            true,
            &mut Recorder::default(),
        )
        .expect(case);
        assert_eq!(entities, [expected], "{case}");
    }
}

#[test]
fn get_message_entities_skips_a_missing_entity_or_type() {
    let input_entities = vec![
        None,
        Some(td_api::TextEntity {
            offset: 0,
            length: 1,
            r#type: None,
        }),
        text_entity(TextEntityType::TextEntityTypeBold),
    ];
    let entities = get_message_entities(None, input_entities, false, &mut Recorder::default())
        .expect("entities");
    assert_eq!(entities, [entity(Type::Bold, 0, 1)]);
}

#[test]
fn get_message_entities_checks_no_user_without_a_user_manager() {
    let r#type = TextEntityType::TextEntityTypeMentionName { user_id: 0 };
    let entities = get_message_entities(
        None,
        vec![text_entity(r#type)],
        false,
        &mut Recorder::default(),
    )
    .expect("a mention");
    assert_eq!(
        entities,
        [MessageEntity::with_user_id(0, 1, UserId::new(0))]
    );
}

#[test]
fn get_message_entities_reads_the_flags_of_a_dates_formatting() {
    let absolute = |time_precision, date_precision, show_day_of_week| {
        Some(
            td_api::DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
                time_precision,
                date_precision,
                show_day_of_week,
            },
        )
    };
    let none = || Some(td_api::DateTimePartPrecision::DateTimePartPrecisionNone);
    let short = || Some(td_api::DateTimePartPrecision::DateTimePartPrecisionShort);
    let long = || Some(td_api::DateTimePartPrecision::DateTimePartPrecisionLong);
    let cases = vec![
        ("no formatting", None, 0),
        (
            "relative",
            Some(td_api::DateTimeFormattingType::DateTimeFormattingTypeRelative),
            1,
        ),
        (
            "a short time, a long date, and the day",
            absolute(short(), long(), true),
            2 | 16 | 32,
        ),
        (
            "a long time and a short date",
            absolute(long(), short(), false),
            4 | 8,
        ),
        ("no precision", absolute(none(), none(), false), 0),
        (
            "missing precisions and the day",
            absolute(None, None, true),
            32,
        ),
    ];
    for (case, formatting_type, date_flags) in cases {
        let r#type = TextEntityType::TextEntityTypeDateTime {
            unix_time: 1,
            formatting_type,
        };
        let entities = get_message_entities(
            None,
            vec![text_entity(r#type)],
            false,
            &mut Recorder::default(),
        )
        .expect(case);
        let date = FormattedDate::new(1, date_flags);
        let expected = MessageEntity::with_date(Type::FormattedDate, 0, 1, date);
        assert_eq!(entities, [expected], "{case}");
    }
}

#[test]
fn get_message_entities_refuses_with_the_pinned_codes_message() {
    let cases = vec![
        (
            "a language that is no UTF-8",
            TextEntityType::TextEntityTypePreCode {
                language: b"\xff".to_vec(),
            },
            b"MessageEntityPreCode.language must be encoded in UTF-8".as_slice(),
        ),
        (
            "a URL that is no UTF-8",
            TextEntityType::TextEntityTypeTextUrl {
                url: b"\xff".to_vec(),
            },
            b"MessageEntityTextUrl.url must be encoded in UTF-8".as_slice(),
        ),
        (
            "an invalid URL",
            TextEntityType::TextEntityTypeTextUrl {
                url: b"example".to_vec(),
            },
            b"Entity URL 'example' is invalid: Wrong HTTP URL".as_slice(),
        ),
        (
            "an invalid user",
            TextEntityType::TextEntityTypeMentionName { user_id: 0 },
            b"User not found".as_slice(),
        ),
        (
            "a negative media timestamp",
            TextEntityType::TextEntityTypeMediaTimestamp {
                media_timestamp: -1,
            },
            b"Invalid media timestamp specified".as_slice(),
        ),
        (
            "an invalid custom emoji",
            TextEntityType::TextEntityTypeCustomEmoji { custom_emoji_id: 0 },
            b"Invalid custom emoji identifier specified".as_slice(),
        ),
        (
            "an invalid date",
            TextEntityType::TextEntityTypeDateTime {
                unix_time: 0,
                formatting_type: None,
            },
            b"Invalid date specified".as_slice(),
        ),
    ];
    for (case, r#type, message) in cases {
        let status = get_message_entities(
            Some(&user_manager()),
            vec![text_entity(r#type)],
            false,
            &mut Recorder::default(),
        )
        .expect_err(case);
        assert_eq!((status.code(), status.message()), (400, message), "{case}");
    }
}

#[test]
fn get_message_entities_from_server_converts_each_entity_a_bot_can_receive() {
    let cases = vec![
        (
            "a mention",
            telegram_api::MessageEntity::MessageEntityMention {
                offset: 0,
                length: 1,
            },
            entity(Type::Mention, 0, 1),
        ),
        (
            "a hashtag",
            telegram_api::MessageEntity::MessageEntityHashtag {
                offset: 0,
                length: 1,
            },
            entity(Type::Hashtag, 0, 1),
        ),
        (
            "a cashtag",
            telegram_api::MessageEntity::MessageEntityCashtag {
                offset: 0,
                length: 1,
            },
            entity(Type::Cashtag, 0, 1),
        ),
        (
            "a phone number",
            telegram_api::MessageEntity::MessageEntityPhone {
                offset: 0,
                length: 1,
            },
            entity(Type::PhoneNumber, 0, 1),
        ),
        (
            "a bot command",
            telegram_api::MessageEntity::MessageEntityBotCommand {
                offset: 0,
                length: 1,
            },
            entity(Type::BotCommand, 0, 1),
        ),
        (
            "a bank card number",
            telegram_api::MessageEntity::MessageEntityBankCard {
                offset: 0,
                length: 1,
            },
            entity(Type::BankCardNumber, 0, 1),
        ),
        (
            "a URL",
            telegram_api::MessageEntity::MessageEntityUrl {
                offset: 0,
                length: 1,
            },
            entity(Type::Url, 0, 1),
        ),
        (
            "an email address",
            telegram_api::MessageEntity::MessageEntityEmail {
                offset: 0,
                length: 1,
            },
            entity(Type::EmailAddress, 0, 1),
        ),
        (
            "bold",
            telegram_api::MessageEntity::MessageEntityBold {
                offset: 0,
                length: 1,
            },
            entity(Type::Bold, 0, 1),
        ),
        (
            "italic",
            telegram_api::MessageEntity::MessageEntityItalic {
                offset: 0,
                length: 1,
            },
            entity(Type::Italic, 0, 1),
        ),
        (
            "underline",
            telegram_api::MessageEntity::MessageEntityUnderline {
                offset: 0,
                length: 1,
            },
            entity(Type::Underline, 0, 1),
        ),
        (
            "strikethrough",
            telegram_api::MessageEntity::MessageEntityStrike {
                offset: 0,
                length: 1,
            },
            entity(Type::Strikethrough, 0, 1),
        ),
        (
            "a spoiler",
            telegram_api::MessageEntity::MessageEntitySpoiler {
                offset: 0,
                length: 1,
            },
            entity(Type::Spoiler, 0, 1),
        ),
        (
            "a block quote",
            telegram_api::MessageEntity::MessageEntityBlockquote {
                collapsed: false,
                offset: 0,
                length: 1,
            },
            entity(Type::BlockQuote, 0, 1),
        ),
        (
            "an expandable block quote",
            telegram_api::MessageEntity::MessageEntityBlockquote {
                collapsed: true,
                offset: 0,
                length: 1,
            },
            entity(Type::ExpandableBlockQuote, 0, 1),
        ),
        (
            "code",
            telegram_api::MessageEntity::MessageEntityCode {
                offset: 0,
                length: 1,
            },
            entity(Type::Code, 0, 1),
        ),
        (
            "pre",
            telegram_api::MessageEntity::MessageEntityPre {
                offset: 0,
                length: 1,
                language: Vec::new(),
            },
            entity(Type::Pre, 0, 1),
        ),
        (
            "pre with a language",
            telegram_api::MessageEntity::MessageEntityPre {
                offset: 0,
                length: 1,
                language: b"rust".to_vec(),
            },
            MessageEntity::new(Type::PreCode, 0, 1, b"rust".to_vec()),
        ),
        (
            "a text URL, checked",
            telegram_api::MessageEntity::MessageEntityTextUrl {
                offset: 0,
                length: 1,
                url: b"https://example.com".to_vec(),
            },
            MessageEntity::new(Type::TextUrl, 0, 1, b"https://example.com/".to_vec()),
        ),
        (
            "a custom emoji",
            telegram_api::MessageEntity::MessageEntityCustomEmoji {
                offset: 0,
                length: 1,
                document_id: 5,
            },
            MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 0, 1, CustomEmojiId::new(5)),
        ),
        (
            "a date",
            telegram_api::MessageEntity::MessageEntityFormattedDate {
                relative: false,
                short_time: true,
                long_time: false,
                short_date: false,
                long_date: true,
                day_of_week: false,
                offset: 0,
                length: 1,
                date: 12345,
            },
            MessageEntity::with_date(Type::FormattedDate, 0, 1, FormattedDate::new(12345, 18)),
        ),
        (
            "a TON address",
            telegram_api::MessageEntity::MessageEntityTonAddress {
                offset: 0,
                length: 1,
            },
            entity(Type::TonAddress, 0, 1),
        ),
    ];
    for (case, server_entity, expected) in cases {
        let entities = get_message_entities_from_server(
            Some(&user_manager()),
            vec![server_entity],
            &mut Recorder::default(),
        );
        assert_eq!(entities, [expected], "{case}");
    }
}

#[test]
fn get_message_entities_from_server_drops_each_entity_it_cannot_take() {
    let cases = vec![
        (
            "an unknown entity",
            telegram_api::MessageEntity::MessageEntityUnknown {
                offset: 0,
                length: 1,
            },
        ),
        (
            "a text URL that fails its check",
            telegram_api::MessageEntity::MessageEntityTextUrl {
                offset: 0,
                length: 1,
                url: b"sftp://google.com".to_vec(),
            },
        ),
        (
            "a mention of an invalid user",
            telegram_api::MessageEntity::MessageEntityMentionName {
                offset: 0,
                length: 1,
                user_id: 0,
            },
        ),
        (
            "a mention of a user the bot does not know",
            telegram_api::MessageEntity::MessageEntityMentionName {
                offset: 0,
                length: 1,
                user_id: 7,
            },
        ),
        (
            "a date that is not valid",
            telegram_api::MessageEntity::MessageEntityFormattedDate {
                relative: true,
                short_time: false,
                long_time: false,
                short_date: false,
                long_date: false,
                day_of_week: false,
                offset: 0,
                length: 1,
                date: 0,
            },
        ),
        (
            "an insertion of a diff",
            telegram_api::MessageEntity::MessageEntityDiffInsert {
                offset: 0,
                length: 1,
            },
        ),
        (
            "a replacement of a diff",
            telegram_api::MessageEntity::MessageEntityDiffReplace {
                offset: 0,
                length: 1,
                old_text: b"b".to_vec(),
            },
        ),
        (
            "a deletion of a diff",
            telegram_api::MessageEntity::MessageEntityDiffDelete {
                offset: 0,
                length: 1,
            },
        ),
    ];
    for (case, server_entity) in cases {
        let entities = get_message_entities_from_server(
            Some(&user_manager()),
            vec![server_entity],
            &mut Recorder::default(),
        );
        assert_eq!(entities, [], "{case}");
    }
}

#[test]
fn get_message_entities_from_server_drops_a_mention_by_id_without_a_user_manager() {
    let server_entity = telegram_api::MessageEntity::MessageEntityMentionName {
        offset: 0,
        length: 1,
        user_id: 7,
    };
    assert_eq!(
        get_message_entities_from_server(None, vec![server_entity], &mut Recorder::default()),
        []
    );
}

#[test]
fn get_message_text_fixes_the_text_with_the_servers_entities() {
    let text = get_message_text(
        Some(&user_manager()),
        b"  ab  ".to_vec(),
        vec![telegram_api::MessageEntity::MessageEntityBold {
            offset: 2,
            length: 2,
        }],
        true,
        true,
        &mut Recorder::default(),
    );
    assert_eq!(
        (text.text.as_slice(), text.entities.as_slice()),
        (b"ab".as_slice(), [entity(Type::Bold, 0, 2)].as_slice())
    );
}

#[test]
fn get_message_text_cleans_a_text_it_cannot_fix_and_finds_no_entities() {
    let cases: &[(&str, &[u8], &[u8])] = &[
        ("a text and a broken entity", b"ab", b"ab"),
        ("invalid UTF-8, which cleaning empties", b"\xff", b""),
    ];
    for (case, message_text, expected) in cases {
        let text = get_message_text(
            Some(&user_manager()),
            message_text.to_vec(),
            vec![telegram_api::MessageEntity::MessageEntityBold {
                offset: -1,
                length: 1,
            }],
            true,
            true,
            &mut Recorder::default(),
        );
        assert_eq!(
            (text.text.as_slice(), text.entities.as_slice()),
            (*expected, [].as_slice()),
            "{case}"
        );
    }
}

#[test]
fn get_formatted_text_trims_unless_asked_not_to_and_counts_the_trimmed_start() {
    let td = Td {
        option_manager: OptionManager,
        user_manager: user_manager(),
    };
    let dialog_id = DialogId::from(UserId::new(1234567890));
    let text = || {
        Some(td_api::FormattedText {
            text: b"  ab  ".to_vec(),
            entities: vec![],
        })
    };

    let mut ltrim_count = 0;
    let trimmed = get_formatted_text(
        &td,
        dialog_id,
        text(),
        false,
        false,
        Some(&mut ltrim_count),
        &mut Recorder::default(),
    )
    .expect("a text");
    assert_eq!(
        (trimmed.text.as_slice(), ltrim_count),
        (b"ab".as_slice(), 2)
    );

    let kept = get_formatted_text(
        &td,
        dialog_id,
        text(),
        false,
        true,
        None,
        &mut Recorder::default(),
    )
    .expect("a text");
    assert_eq!(kept.text, b"  ab  ");
}

#[test]
fn get_input_message_entities_encodes_each_type_a_bot_sets() {
    let cases = vec![
        (
            "bold",
            entity(Type::Bold, 0, 1),
            telegram_api::MessageEntity::MessageEntityBold {
                offset: 0,
                length: 1,
            },
        ),
        (
            "italic",
            entity(Type::Italic, 0, 1),
            telegram_api::MessageEntity::MessageEntityItalic {
                offset: 0,
                length: 1,
            },
        ),
        (
            "underline",
            entity(Type::Underline, 0, 1),
            telegram_api::MessageEntity::MessageEntityUnderline {
                offset: 0,
                length: 1,
            },
        ),
        (
            "strikethrough",
            entity(Type::Strikethrough, 0, 1),
            telegram_api::MessageEntity::MessageEntityStrike {
                offset: 0,
                length: 1,
            },
        ),
        (
            "a spoiler",
            entity(Type::Spoiler, 0, 1),
            telegram_api::MessageEntity::MessageEntitySpoiler {
                offset: 0,
                length: 1,
            },
        ),
        (
            "a block quote",
            entity(Type::BlockQuote, 0, 1),
            telegram_api::MessageEntity::MessageEntityBlockquote {
                collapsed: false,
                offset: 0,
                length: 1,
            },
        ),
        (
            "an expandable block quote",
            entity(Type::ExpandableBlockQuote, 0, 1),
            telegram_api::MessageEntity::MessageEntityBlockquote {
                collapsed: true,
                offset: 0,
                length: 1,
            },
        ),
        (
            "code",
            entity(Type::Code, 0, 1),
            telegram_api::MessageEntity::MessageEntityCode {
                offset: 0,
                length: 1,
            },
        ),
        (
            "pre",
            entity(Type::Pre, 0, 1),
            telegram_api::MessageEntity::MessageEntityPre {
                offset: 0,
                length: 1,
                language: Vec::new(),
            },
        ),
        (
            "pre with a language",
            MessageEntity::new(Type::PreCode, 0, 1, b"rust".to_vec()),
            telegram_api::MessageEntity::MessageEntityPre {
                offset: 0,
                length: 1,
                language: b"rust".to_vec(),
            },
        ),
        (
            "a text URL",
            MessageEntity::new(Type::TextUrl, 0, 1, b"https://example.com/".to_vec()),
            telegram_api::MessageEntity::MessageEntityTextUrl {
                offset: 0,
                length: 1,
                url: b"https://example.com/".to_vec(),
            },
        ),
        (
            "a mention by ID",
            MessageEntity::with_user_id(0, 1, UserId::new(7)),
            telegram_api::MessageEntity::InputMessageEntityMentionName {
                offset: 0,
                length: 1,
                user_id: telegram_api::InputUser::InputUser {
                    user_id: 7,
                    access_hash: 0,
                },
            },
        ),
        (
            "a mention of the bot itself",
            MessageEntity::with_user_id(0, 1, UserId::new(42)),
            telegram_api::MessageEntity::InputMessageEntityMentionName {
                offset: 0,
                length: 1,
                user_id: telegram_api::InputUser::InputUserSelf,
            },
        ),
        (
            "a custom emoji",
            MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 0, 1, CustomEmojiId::new(5)),
            telegram_api::MessageEntity::MessageEntityCustomEmoji {
                offset: 0,
                length: 1,
                document_id: 5,
            },
        ),
        (
            "a date",
            MessageEntity::with_date(Type::FormattedDate, 0, 1, FormattedDate::new(12345, 2)),
            telegram_api::MessageEntity::MessageEntityFormattedDate {
                relative: false,
                short_time: true,
                long_time: false,
                short_date: false,
                long_date: false,
                day_of_week: false,
                offset: 0,
                length: 1,
                date: 12345,
            },
        ),
    ];
    for (case, entity, expected) in cases {
        assert_eq!(
            get_input_message_entities(&user_manager(), &[entity], &mut Recorder::default()),
            [expected],
            "{case}"
        );
    }
}

#[test]
fn get_input_message_entities_leaves_out_each_type_a_bot_cannot_set() {
    let cases = vec![
        ("a mention", entity(Type::Mention, 0, 1)),
        ("a hashtag", entity(Type::Hashtag, 0, 1)),
        ("a bot command", entity(Type::BotCommand, 0, 1)),
        ("a URL", entity(Type::Url, 0, 1)),
        ("an email address", entity(Type::EmailAddress, 0, 1)),
        ("a cashtag", entity(Type::Cashtag, 0, 1)),
        ("a phone number", entity(Type::PhoneNumber, 0, 1)),
        ("a bank card number", entity(Type::BankCardNumber, 0, 1)),
        (
            "a media timestamp",
            MessageEntity::with_media_timestamp(Type::MediaTimestamp, 0, 1, 30),
        ),
        ("a TON address", entity(Type::TonAddress, 0, 1)),
    ];
    for (case, entity) in cases {
        assert_eq!(
            get_input_message_entities(&user_manager(), &[entity], &mut Recorder::default()),
            [],
            "{case}"
        );
    }
}

#[test]
fn get_input_message_entities_sends_splittable_entities_after_the_others() {
    let entities = [entity(Type::Bold, 0, 1), entity(Type::Code, 2, 1)];
    assert_eq!(
        get_input_message_entities(&user_manager(), &entities, &mut Recorder::default()),
        [
            telegram_api::MessageEntity::MessageEntityCode {
                offset: 2,
                length: 1,
            },
            telegram_api::MessageEntity::MessageEntityBold {
                offset: 0,
                length: 1,
            },
        ]
    );
}

#[test]
fn get_input_message_entities_sends_100_entities_at_most_besides_custom_emoji() {
    let code = |index| entity(Type::Code, 2 * index, 1);
    let bold = |index| entity(Type::Bold, 2 * index, 1);
    let custom_emoji = |index| {
        MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 2 * index, 1, CustomEmojiId::new(5))
    };
    // Each case counts the entities sent as code, as bold, and as custom emoji.
    let cases: Vec<(&str, Vec<MessageEntity>, [usize; 3])> = vec![
        (
            "101 code entities",
            (0..101).map(code).collect(),
            [100, 0, 0],
        ),
        (
            "100 code entities and 3 custom emoji",
            (0..100)
                .map(code)
                .chain((100..103).map(custom_emoji))
                .collect(),
            [100, 0, 3],
        ),
        (
            "99 code entities and 3 bold ones, sent last",
            (0..99).map(code).chain((99..102).map(bold)).collect(),
            [99, 1, 0],
        ),
    ];
    for (case, entities, expected) in cases {
        let sent = get_input_message_entities(&user_manager(), &entities, &mut Recorder::default());
        let count = |is_type: fn(&telegram_api::MessageEntity) -> bool| {
            sent.iter().filter(|entity| is_type(entity)).count()
        };
        let counts = [
            count(|entity| {
                matches!(
                    entity,
                    telegram_api::MessageEntity::MessageEntityCode { .. }
                )
            }),
            count(|entity| {
                matches!(
                    entity,
                    telegram_api::MessageEntity::MessageEntityBold { .. }
                )
            }),
            count(|entity| {
                matches!(
                    entity,
                    telegram_api::MessageEntity::MessageEntityCustomEmoji { .. }
                )
            }),
        ];
        assert_eq!(counts, expected, "{case}");
    }
}

#[test]
fn a_text_reads_back_with_each_entity_a_bot_sets_but_a_mention_by_id() {
    let entities = vec![
        entity(Type::Bold, 0, 1),
        entity(Type::Italic, 2, 1),
        entity(Type::Underline, 4, 1),
        entity(Type::Strikethrough, 6, 1),
        entity(Type::Spoiler, 8, 1),
        entity(Type::BlockQuote, 10, 1),
        entity(Type::ExpandableBlockQuote, 12, 1),
        entity(Type::Code, 14, 1),
        entity(Type::Pre, 16, 1),
        MessageEntity::new(Type::PreCode, 18, 1, b"rust".to_vec()),
        MessageEntity::new(Type::TextUrl, 20, 1, b"https://example.com/".to_vec()),
        MessageEntity::with_custom_emoji_id(Type::CustomEmoji, 22, 1, CustomEmojiId::new(5)),
        MessageEntity::with_date(Type::FormattedDate, 24, 1, FormattedDate::new(12345, 2)),
    ];
    let text = b"a b c d e f g h i j k l m";
    let read_back = get_message_text(
        Some(&user_manager()),
        text.to_vec(),
        get_input_message_entities(&user_manager(), &entities, &mut Recorder::default()),
        true,
        true,
        &mut Recorder::default(),
    );
    assert_eq!(
        (read_back.text.as_slice(), read_back.entities),
        (text.as_slice(), entities)
    );
}
