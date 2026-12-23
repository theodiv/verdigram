use super::*;

fn read(text: &[u8], entities: &str) -> Result<Vec<Option<td_api::TextEntity>>> {
    let query = Query {
        args: vec![
            (b"text".as_slice(), text),
            (b"entities".as_slice(), entities.as_bytes()),
        ],
    };
    let td_api::InputMessageContent::InputMessageText { text } =
        process_send_message_query(&query)?;
    Ok(text.expect("a formatted text").entities)
}

fn refusal(case: &str, text: &[u8], entities: &str) -> (i32, String) {
    let status = read(text, entities).expect_err(case);
    (
        status.code(),
        String::from_utf8_lossy(status.message()).into_owned(),
    )
}

fn entity(offset: i32, length: i32, r#type: TextEntityType) -> Option<td_api::TextEntity> {
    Some(td_api::TextEntity {
        offset,
        length,
        r#type: Some(r#type),
    })
}

fn date_time_entities(format: &str) -> String {
    let fields = format!(r#""unix_time":1,"date_time_format":"{format}""#);
    format!(r#"[{{"offset":0,"length":1,"type":"date_time",{fields}}}]"#)
}

fn absolute(
    time_precision: Option<DateTimePartPrecision>,
    date_precision: Option<DateTimePartPrecision>,
    show_day_of_week: bool,
) -> Option<DateTimeFormattingType> {
    Some(DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
        time_precision,
        date_precision,
        show_day_of_week,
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
fn store_writes_no_text_for_a_message_without_one() {
    let message = td_api::Message { content: None };
    assert_eq!(JsonMessage { message: &message }.store(), b"");
}

#[test]
fn each_type_a_bot_can_set_reaches_tdlib_as_its_type() {
    let cases = [
        (
            "bold",
            r#""type":"bold""#,
            TextEntityType::TextEntityTypeBold,
        ),
        (
            "italic",
            r#""type":"italic""#,
            TextEntityType::TextEntityTypeItalic,
        ),
        (
            "underline",
            r#""type":"underline""#,
            TextEntityType::TextEntityTypeUnderline,
        ),
        (
            "strikethrough",
            r#""type":"strikethrough""#,
            TextEntityType::TextEntityTypeStrikethrough,
        ),
        (
            "spoiler",
            r#""type":"spoiler""#,
            TextEntityType::TextEntityTypeSpoiler,
        ),
        (
            "code",
            r#""type":"code""#,
            TextEntityType::TextEntityTypeCode,
        ),
        ("pre", r#""type":"pre""#, TextEntityType::TextEntityTypePre),
        (
            "pre with an empty language",
            r#""type":"pre","language":"""#,
            TextEntityType::TextEntityTypePre,
        ),
        (
            "pre with a language",
            r#""type":"pre","language":"rust""#,
            TextEntityType::TextEntityTypePreCode {
                language: b"rust".to_vec(),
            },
        ),
        (
            "text_link",
            r#""type":"text_link","url":"https://example.com/""#,
            TextEntityType::TextEntityTypeTextUrl {
                url: b"https://example.com/".to_vec(),
            },
        ),
        (
            "text_mention",
            r#""type":"text_mention","user":{"id":7,"is_bot":false,"first_name":"Ann"}"#,
            TextEntityType::TextEntityTypeMentionName { user_id: 7 },
        ),
        (
            "custom_emoji",
            r#""type":"custom_emoji","custom_emoji_id":"5368324170671202286""#,
            TextEntityType::TextEntityTypeCustomEmoji {
                custom_emoji_id: 5_368_324_170_671_202_286,
            },
        ),
        (
            "blockquote",
            r#""type":"blockquote""#,
            TextEntityType::TextEntityTypeBlockQuote,
        ),
        (
            "expandable_blockquote",
            r#""type":"expandable_blockquote""#,
            TextEntityType::TextEntityTypeExpandableBlockQuote,
        ),
        (
            "date_time without a format",
            r#""type":"date_time","unix_time":1767225600"#,
            TextEntityType::TextEntityTypeDateTime {
                unix_time: 1_767_225_600,
                formatting_type: None,
            },
        ),
    ];
    for (case, fields, r#type) in cases {
        let entities = format!(r#"[{{"offset":1,"length":2,{fields}}}]"#);
        assert_eq!(
            read(b"abc", &entities).expect(case),
            [entity(1, 2, r#type)],
            "{case}"
        );
    }
}

#[test]
fn each_type_tdlib_finds_itself_drops_out() {
    let found_types = [
        "mention",
        "hashtag",
        "cashtag",
        "bot_command",
        "url",
        "email",
        "phone_number",
        "bank_card_number",
        "ton_address",
    ];
    for found_type in found_types {
        let entities = [
            r#"{"offset":0,"length":1,"type":"bold"}"#,
            &format!(r#"{{"offset":1,"length":1,"type":"{found_type}"}}"#),
            r#"{"offset":2,"length":1,"type":"italic"}"#,
        ];
        let entities = format!("[{}]", entities.join(","));
        assert_eq!(
            read(b"abc", &entities).expect(found_type),
            [
                entity(0, 1, TextEntityType::TextEntityTypeBold),
                entity(2, 1, TextEntityType::TextEntityTypeItalic),
            ],
            "{found_type}"
        );
    }
}

#[test]
fn entities_that_hold_no_json_array_give_no_entity() {
    let cases = [
        ("nothing", ""),
        ("no JSON", r#"[{"offset":0,"length":1,"type":"bold""#),
        (
            "an entity outside an array",
            r#"{"offset":0,"length":1,"type":"bold"}"#,
        ),
        ("null", "null"),
    ];
    for (case, entities) in cases {
        assert_eq!(read(b"abc", entities).expect(case), [], "{case}");
    }
}

#[test]
fn an_empty_array_of_entities_gives_no_entity() {
    assert_eq!(read(b"abc", "[]").expect("an empty array"), []);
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

#[test]
fn each_malformed_entity_refuses_the_text_with_the_servers_message() {
    let cases = [
        ("an entity that is no object", "[1]", "expected an Object"),
        (
            "an entity that is no object after a valid one",
            r#"[{"offset":0,"length":1,"type":"bold"},null]"#,
            "expected an Object",
        ),
        (
            "an entity without an offset",
            r#"[{"length":1,"type":"bold"}]"#,
            r#"Can't find field "offset""#,
        ),
        (
            "an entity without a length",
            r#"[{"offset":0,"type":"bold"}]"#,
            r#"Can't find field "length""#,
        ),
        (
            "an entity of a type TDLib finds, without an offset",
            r#"[{"length":1,"type":"url"}]"#,
            r#"Can't find field "offset""#,
        ),
        (
            "an entity without a type",
            r#"[{"offset":0,"length":1}]"#,
            r#"Can't find field "type""#,
        ),
        (
            "an empty type",
            r#"[{"offset":0,"length":1,"type":""}]"#,
            "Type is not specified",
        ),
        (
            "an unknown type",
            r#"[{"offset":0,"length":1,"type":"underlined"}]"#,
            "Unsupported type specified",
        ),
        (
            "a type in capitals",
            r#"[{"offset":0,"length":1,"type":"BOLD"}]"#,
            "Unsupported type specified",
        ),
        (
            "a language that is no string",
            r#"[{"offset":0,"length":1,"type":"pre","language":true}]"#,
            r#"Field "language" must be of type String"#,
        ),
        (
            "a text link without a URL",
            r#"[{"offset":0,"length":1,"type":"text_link"}]"#,
            r#"Can't find field "url""#,
        ),
        (
            "a user that is no object",
            r#"[{"offset":0,"length":1,"type":"text_mention","user":7}]"#,
            r#"Field "user" must be of type Object"#,
        ),
        (
            "a user without an ID",
            r#"[{"offset":0,"length":1,"type":"text_mention","user":{}}]"#,
            r#"Can't find field "id""#,
        ),
        (
            "a custom emoji ID that is no integer",
            r#"[{"offset":0,"length":1,"type":"custom_emoji","custom_emoji_id":"x"}]"#,
            r#"Field "custom_emoji_id" must be a valid Number"#,
        ),
        (
            "a date and time without a Unix time",
            r#"[{"offset":0,"length":1,"type":"date_time"}]"#,
            r#"Can't find field "unix_time""#,
        ),
        (
            "a date and time format that is no string",
            r#"[{"offset":0,"length":1,"type":"date_time","unix_time":1,"date_time_format":[]}]"#,
            r#"Field "date_time_format" must be of type String"#,
        ),
    ];
    for (case, entities, message) in cases {
        assert_eq!(
            refusal(case, b"abc", entities),
            (400, format!("Can't parse MessageEntity: {message}")),
            "{case}"
        );
    }
}

#[test]
fn each_date_time_format_reaches_tdlib_as_its_formatting_type() {
    let short = || Some(DateTimePartPrecision::DateTimePartPrecisionShort);
    let long = || Some(DateTimePartPrecision::DateTimePartPrecisionLong);
    let cases = [
        ("an empty format", "", None),
        (
            "relative",
            "r",
            Some(DateTimeFormattingType::DateTimeFormattingTypeRelative),
        ),
        (
            "relative in a capital",
            "R",
            Some(DateTimeFormattingType::DateTimeFormattingTypeRelative),
        ),
        ("a short time", "t", absolute(short(), None, false)),
        ("a long time", "T", absolute(long(), None, false)),
        ("a short date", "d", absolute(None, short(), false)),
        ("a long date", "D", absolute(None, long(), false)),
        ("the day of the week", "w", absolute(None, None, true)),
        (
            "the day of the week in a capital",
            "W",
            absolute(None, None, true),
        ),
        ("every part", "WDT", absolute(long(), long(), true)),
        (
            "a later letter of a part",
            "tT",
            absolute(long(), None, false),
        ),
        ("a repeated letter", "dd", absolute(None, short(), false)),
    ];
    for (case, format, formatting_type) in cases {
        assert_eq!(
            read(b"abc", &date_time_entities(format)).expect(case),
            [entity(
                0,
                1,
                TextEntityType::TextEntityTypeDateTime {
                    unix_time: 1,
                    formatting_type,
                },
            )],
            "{case}"
        );
    }
}

#[test]
fn a_date_time_format_outside_the_servers_letters_refuses_the_text() {
    let cases = [
        ("relative twice", "rr"),
        ("relative beside another letter", "rt"),
        ("an unknown letter", "tx"),
        ("a space", " t"),
        ("a letter past ASCII", "\u{e9}"),
    ];
    for (case, format) in cases {
        assert_eq!(
            refusal(case, b"abc", &date_time_entities(format)),
            (
                400,
                "Can't parse MessageEntity: Invalid date-time format specified".to_owned()
            ),
            "{case}"
        );
    }
}

#[test]
fn the_texts_own_checks_answer_before_an_entitys_error() {
    let long_text = vec![b'a'; (1 << 15) + 1];
    let cases: [(&str, &[u8], &str); 2] = [
        ("an empty text", b"", "Message text is empty"),
        (
            "a text past the server's cap",
            &long_text,
            "Text is too long",
        ),
    ];
    for (case, text, message) in cases {
        assert_eq!(
            refusal(case, text, "[1]"),
            (400, message.to_owned()),
            "{case}"
        );
    }
}
