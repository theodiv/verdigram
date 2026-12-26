use super::*;

use crate::runtime::Event;

fn read(text: &[u8], entities: &str) -> Result<Vec<Option<td_api::TextEntity>>> {
    let query = Query {
        args: vec![
            (b"text".as_slice(), text),
            (b"entities".as_slice(), entities.as_bytes()),
        ],
    };
    let td_api::InputMessageContent::InputMessageText { text } =
        process_send_message_query(&query, &mut Recorder::default())?;
    Ok(text.expect("a formatted text").entities)
}

fn entity(offset: i32, length: i32, r#type: TextEntityType) -> Option<td_api::TextEntity> {
    Some(td_api::TextEntity {
        offset,
        length,
        r#type: Some(r#type),
    })
}

#[test]
fn fail_query_with_error_answers_with_the_code_and_the_description_the_server_writes() {
    type Case = (
        &'static str,
        i32,
        &'static [u8],
        &'static [u8],
        i32,
        &'static [u8],
    );
    let cases: &[Case] = &[
        (
            "a code under 400",
            0,
            b"Type is not specified",
            b"",
            400,
            b"Bad Request: type is not specified",
        ),
        (
            "404",
            404,
            b"Not Found",
            b"",
            400,
            b"Bad Request: not Found",
        ),
        (
            "403 for a name of Telegram's servers",
            403,
            b"CHAT_WRITE_FORBIDDEN",
            b"",
            400,
            b"Bad Request: CHAT_WRITE_FORBIDDEN",
        ),
        (
            "403 for a sentence",
            403,
            b"Bot was blocked",
            b"",
            403,
            b"Forbidden: bot was blocked",
        ),
        (
            "401",
            401,
            b"Not authorized",
            b"",
            401,
            b"Unauthorized: not authorized",
        ),
        (
            "500",
            500,
            b"Request aborted",
            b"",
            500,
            b"Internal Server Error: request aborted",
        ),
        (
            "a code without a prefix",
            406,
            b"FROZEN_METHOD_INVALID",
            b"",
            400,
            b"Bad Request: FROZEN_METHOD_INVALID",
        ),
        (
            "a 400 with a default message",
            400,
            b"Text is too long",
            b"Caption is too long",
            400,
            b"Bad Request: caption is too long",
        ),
        (
            "a description that has its prefix",
            400,
            b"Bad Request: wrong text",
            b"",
            400,
            b"Bad Request: wrong text",
        ),
        ("an empty message", 400, b"", b"", 400, b"Bad Request"),
        ("one byte", 400, b"X", b"", 400, b"Bad Request: x"),
        (
            "a second byte that is a capital letter",
            400,
            b"URL is wrong",
            b"",
            400,
            b"Bad Request: URL is wrong",
        ),
        (
            "a second byte that is an underscore",
            400,
            b"A_B",
            b"",
            400,
            b"Bad Request: A_B",
        ),
    ];
    for (case, error_code, error_message, default_message, code, description) in cases {
        let error = fail_query_with_error(*error_code, error_message, default_message);
        assert_eq!(
            (error.error_code, error.description.as_slice()),
            (*code, *description),
            "{case}"
        );
    }
}

#[test]
fn store_writes_no_text_and_no_entities_for_a_message_without_content() {
    let message = td_api::Message { content: None };
    assert_eq!(
        JsonMessage { message: &message }.store(),
        (b"".as_slice(), None)
    );
}

#[test]
fn json_entity_store_names_each_type_tdlib_finds() {
    let cases = [
        ("mention", TextEntityType::TextEntityTypeMention),
        ("hashtag", TextEntityType::TextEntityTypeHashtag),
        ("cashtag", TextEntityType::TextEntityTypeCashtag),
        ("bot_command", TextEntityType::TextEntityTypeBotCommand),
        ("url", TextEntityType::TextEntityTypeUrl),
        ("email", TextEntityType::TextEntityTypeEmailAddress),
        ("phone_number", TextEntityType::TextEntityTypePhoneNumber),
        (
            "bank_card_number",
            TextEntityType::TextEntityTypeBankCardNumber,
        ),
        ("ton_address", TextEntityType::TextEntityTypeTonAddress),
    ];
    for (name, r#type) in cases {
        let entity = entity(1, 2, r#type).expect("an entity");

        assert_eq!(
            JsonEntity::store(&entity),
            Some(JsonEntity {
                offset: 1,
                length: 2,
                r#type: name.as_bytes(),
                ..JsonEntity::default()
            }),
            "{name}"
        );
    }
}

#[test]
fn json_entity_store_writes_a_text_mentions_user_as_its_id() {
    let entity = entity(
        0,
        1,
        TextEntityType::TextEntityTypeMentionName { user_id: 7 },
    )
    .expect("an entity");

    assert_eq!(
        JsonEntity::store(&entity),
        Some(JsonEntity {
            offset: 0,
            length: 1,
            r#type: b"text_mention",
            user: Some(7),
            ..JsonEntity::default()
        })
    );
}

#[test]
fn json_vector_entities_store_skips_a_media_timestamp() {
    let entities = [
        entity(
            0,
            1,
            TextEntityType::TextEntityTypeMediaTimestamp { media_timestamp: 5 },
        ),
        entity(1, 1, TextEntityType::TextEntityTypeBold),
    ];

    assert_eq!(
        JsonVectorEntities {
            entities: &entities
        }
        .store(),
        [JsonEntity {
            offset: 1,
            length: 1,
            r#type: b"bold",
            ..JsonEntity::default()
        }]
    );
}

#[test]
fn offsets_and_lengths_reach_tdlib_as_the_bot_gives_them() {
    let cases = [
        ("a negative offset", -1, 1),
        ("a negative length", 0, -5),
        ("an empty entity", 0, 0),
        ("an entity past the text's end", 7, 9),
    ];
    for (case, offset, length) in cases {
        let entities = format!(r#"[{{"offset":{offset},"length":{length},"type":"bold"}}]"#);
        assert_eq!(
            read(b"abc", &entities).expect(case),
            [entity(offset, length, TextEntityType::TextEntityTypeBold)],
            "{case}"
        );
    }
}

fn read_parsed(
    text: &[u8],
    parse_mode: &[u8],
    entities: &str,
) -> (Result<td_api::FormattedText>, Recorder) {
    let query = Query {
        args: vec![
            (b"text".as_slice(), text),
            (b"parse_mode".as_slice(), parse_mode),
            (b"entities".as_slice(), entities.as_bytes()),
        ],
    };
    let mut recorder = Recorder::default();
    let read = process_send_message_query(&query, &mut recorder).map(
        |td_api::InputMessageContent::InputMessageText { text }| text.expect("a formatted text"),
    );
    (read, recorder)
}

fn bold_a() -> td_api::FormattedText {
    td_api::FormattedText {
        text: b"a".to_vec(),
        entities: vec![entity(0, 1, TextEntityType::TextEntityTypeBold)],
    }
}

#[test]
fn a_parse_mode_is_read_in_any_case_of_its_name() {
    let cases: &[(&str, &[u8])] = &[
        ("HTML", b"<b>a</b>"),
        ("html", b"<b>a</b>"),
        ("MarkdownV2", b"*a*"),
        ("markdownv2", b"*a*"),
        ("Markdown", b"*a*"),
        ("MARKDOWN", b"*a*"),
    ];
    for (parse_mode, text) in cases {
        let (read, _) = read_parsed(text, parse_mode.as_bytes(), "");
        let formatted_text = read.unwrap_or_else(|err| panic!("{parse_mode}: {err:?}"));
        assert_eq!(formatted_text, bold_a(), "{parse_mode}");
    }
}

#[test]
fn markdown_reads_markdown_and_markdownv2_reads_markdownv2() {
    let (read, _) = read_parsed(b"a.b", b"markdown", "");
    assert_eq!(read.expect("Markdown").text, b"a.b");

    let (read, _) = read_parsed(b"a.b", b"markdownv2", "");
    let err = read.expect_err("MarkdownV2");
    assert_eq!(
        (err.code(), err.message()),
        (
            400,
            b"Can't parse entities: Character '.' is reserved and must be escaped with the \
              preceding '\\'"
                .as_slice()
        )
    );
}

#[test]
fn an_empty_parse_mode_or_none_reads_the_entities() {
    for parse_mode in ["", "none", "NONE"] {
        let (read, _) = read_parsed(
            b"*a*",
            parse_mode.as_bytes(),
            r#"[{"type":"italic","offset":0,"length":3}]"#,
        );
        assert_eq!(
            read.unwrap_or_else(|err| panic!("{parse_mode:?}: {err:?}")),
            td_api::FormattedText {
                text: b"*a*".to_vec(),
                entities: vec![entity(0, 3, TextEntityType::TextEntityTypeItalic)],
            },
            "{parse_mode:?}"
        );
    }
}

#[test]
fn a_parse_mode_ignores_the_entities() {
    let (read, _) = read_parsed(
        b"<b>a</b>",
        b"HTML",
        r#"[{"type":"italic","offset":0,"length":1}]"#,
    );
    assert_eq!(read.expect("HTML"), bold_a());
}

#[test]
fn an_unknown_parse_mode_is_refused_after_the_texts_cap() {
    let cases: &[(&str, Vec<u8>, &[u8])] = &[
        (
            "a text at the cap",
            vec![b'a'; 32_768],
            b"Unsupported parse_mode",
        ),
        (
            "a text past the cap",
            vec![b'a'; 32_769],
            b"Text is too long",
        ),
    ];
    for (case, text, message) in cases {
        let (read, _) = read_parsed(text, b"markdownv3", "");
        let err = read.expect_err(case);
        assert_eq!((err.code(), err.message()), (400, *message), "{case}");
    }
}

#[test]
fn a_parse_mode_passes_on_tdlibs_refusal_of_a_text_that_is_not_utf8() {
    let (read, _) = read_parsed(b"a\xff", b"HTML", "");
    let err = read.expect_err("a text that is not UTF-8");
    assert_eq!(
        (err.code(), err.message()),
        (400, b"Text must be encoded in UTF-8".as_slice())
    );
}

#[test]
fn a_parse_mode_keeps_each_carriage_return_of_the_text() {
    let (read, _) = read_parsed(b"a\rb\r\n", b"HTML", "");
    assert_eq!(read.expect("HTML").text, b"a\rb\r\n");
}

#[test]
fn a_parse_mode_raises_the_parses_events_into_the_recorder() {
    let (read, recorder) = read_parsed(b"<a href=\"http://[::1%lo0]/\">a</a>", b"HTML", "");
    assert_eq!(read.expect("HTML").text, b"a");
    assert!(recorder.events() == [Event::Ipv6Host]);
}
