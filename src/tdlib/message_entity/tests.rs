use super::*;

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
    // Each case holds its name, its text and entities, whether it allows an
    // empty text, and the message it is refused with.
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
        )
        .expect(case);
        assert_eq!(text, *expected_text, "{case}");
        assert_eq!(entities, *expected_entities, "{case}");
    }
}

#[test]
fn merge_new_entities_adds_each_new_entity_that_fits_among_the_entities() {
    // Each case holds its name, its entities, its new entities, and the merged
    // entities.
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
        merge_new_entities(&mut merged, new_entities);
        assert_eq!(merged, expected, "{case}");
    }
}
