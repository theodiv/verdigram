use super::*;

fn read(text: &[u8], entities: &str) -> Result<Vec<Option<td_api::TextEntity>>> {
    let query = Query {
        args: vec![
            (b"text".as_slice(), text),
            (b"entities".as_slice(), entities.as_bytes()),
        ],
    };
    let td_api::InputMessageContent::InputMessageText { text } =
        process_send_message_query(&query, &mut Recorder::default())?
    else {
        panic!("a text's content");
    };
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
fn store_writes_each_captioned_medias_caption_and_its_entities() {
    let caption = || {
        Some(td_api::FormattedText {
            text: b"a".to_vec(),
            entities: vec![entity(0, 1, TextEntityType::TextEntityTypeBold)],
        })
    };
    let contents = [
        td_api::MessageContent::MessageAnimation { caption: caption() },
        td_api::MessageContent::MessageAudio { caption: caption() },
        td_api::MessageContent::MessageDocument { caption: caption() },
        td_api::MessageContent::MessagePaidMedia { caption: caption() },
        td_api::MessageContent::MessagePhoto { caption: caption() },
        td_api::MessageContent::MessageVideo { caption: caption() },
        td_api::MessageContent::MessageVoiceNote { caption: caption() },
        td_api::MessageContent::MessageWidget { caption: caption() },
    ];

    for content in contents {
        let message = td_api::Message {
            content: Some(content),
        };
        assert_eq!(
            JsonMessage { message: &message }.store(),
            (
                b"a".as_slice(),
                Some(vec![JsonEntity {
                    offset: 0,
                    length: 1,
                    r#type: b"bold",
                    ..JsonEntity::default()
                }])
            ),
            "{message:?}"
        );
    }
}

#[test]
fn store_writes_neither_an_empty_caption_nor_its_entities() {
    let message = td_api::Message {
        content: Some(td_api::MessageContent::MessagePhoto {
            caption: Some(td_api::FormattedText {
                text: Vec::new(),
                entities: vec![entity(0, 1, TextEntityType::TextEntityTypeBold)],
            }),
        }),
    };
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

#[test]
fn a_parse_mode_keeps_each_carriage_return_of_the_text() {
    let query = Query {
        args: vec![
            (b"text".as_slice(), b"a\rb\r\n".as_slice()),
            (b"parse_mode".as_slice(), b"HTML".as_slice()),
        ],
    };

    let td_api::InputMessageContent::InputMessageText { text } =
        process_send_message_query(&query, &mut Recorder::default()).expect("HTML")
    else {
        panic!("a text's content");
    };

    assert_eq!(text.expect("a formatted text").text, b"a\rb\r\n");
}

#[test]
fn each_media_send_puts_its_caption_and_caption_entities_in_its_content() {
    type Process = fn(&Query<'_>, &mut Recorder) -> Result<td_api::InputMessageContent>;
    let query = Query {
        args: vec![
            (b"caption".as_slice(), b"ab".as_slice()),
            (
                b"caption_entities".as_slice(),
                br#"[{"offset":0,"length":1,"type":"bold"}]"#.as_slice(),
            ),
            (
                b"entities".as_slice(),
                br#"[{"offset":1,"length":1,"type":"italic"}]"#.as_slice(),
            ),
        ],
    };
    let caption = || {
        Some(td_api::FormattedText {
            text: b"ab".to_vec(),
            entities: vec![entity(0, 1, TextEntityType::TextEntityTypeBold)],
        })
    };
    let cases: [(&str, Process, td_api::InputMessageContent); 10] = [
        (
            "sendAnimation",
            process_send_animation_query,
            td_api::InputMessageContent::InputMessageAnimation { caption: caption() },
        ),
        (
            "sendAudio",
            process_send_audio_query,
            td_api::InputMessageContent::InputMessageAudio { caption: caption() },
        ),
        (
            "sendDocument",
            process_send_document_query,
            td_api::InputMessageContent::InputMessageDocument { caption: caption() },
        ),
        (
            "sendPhoto",
            process_send_photo_query,
            td_api::InputMessageContent::InputMessagePhoto { caption: caption() },
        ),
        (
            "sendLivePhoto",
            process_send_live_photo_query,
            td_api::InputMessageContent::InputMessagePhoto { caption: caption() },
        ),
        (
            "sendVideo",
            process_send_video_query,
            td_api::InputMessageContent::InputMessageVideo { caption: caption() },
        ),
        (
            "sendVoice",
            process_send_voice_query,
            td_api::InputMessageContent::InputMessageVoiceNote { caption: caption() },
        ),
        (
            "sendPaidMedia",
            process_send_paid_media_query,
            td_api::InputMessageContent::InputMessagePaidMedia { caption: caption() },
        ),
        (
            "sendWidget",
            process_send_widget_query,
            td_api::InputMessageContent::InputMessageWidget { caption: caption() },
        ),
        (
            "sendSharedWidget",
            process_send_shared_widget_query,
            td_api::InputMessageContent::InputMessageSharedWidget { caption: caption() },
        ),
    ];
    for (method, process, content) in cases {
        assert_eq!(
            process(&query, &mut Recorder::default()).expect(method),
            content,
            "{method}"
        );
    }
}

#[test]
fn get_caption_reads_the_markup_of_its_parse_mode() {
    let query = Query {
        args: vec![
            (b"caption".as_slice(), b"<b>a</b>".as_slice()),
            (b"parse_mode".as_slice(), b"HTML".as_slice()),
        ],
    };

    assert_eq!(
        get_caption(&query, &mut Recorder::default()).expect("HTML"),
        td_api::FormattedText {
            text: b"a".to_vec(),
            entities: vec![entity(0, 1, TextEntityType::TextEntityTypeBold)],
        }
    );
}

#[test]
fn an_empty_caption_has_its_entities_read_where_an_empty_text_is_refused() {
    let entities = br#"[{"offset":0,"length":1}]"#.as_slice();
    let text_query = Query {
        args: vec![
            (b"text".as_slice(), b"".as_slice()),
            (b"entities".as_slice(), entities),
        ],
    };
    let caption_query = Query {
        args: vec![
            (b"caption".as_slice(), b"".as_slice()),
            (b"caption_entities".as_slice(), entities),
        ],
    };
    let recorder = &mut Recorder::default();
    let cases: [(&str, Option<Status>, &[u8]); 4] = [
        (
            "editMessageText",
            process_edit_message_text_query(&text_query, recorder).err(),
            b"Message text is empty",
        ),
        (
            "editEphemeralMessageText",
            process_edit_ephemeral_message_text_query(&text_query, recorder).err(),
            b"Message text is empty",
        ),
        (
            "editMessageCaption",
            process_edit_message_caption_query(&caption_query, recorder).err(),
            b"Can't parse MessageEntity: Can't find field \"type\"",
        ),
        (
            "editEphemeralMessageCaption",
            process_edit_ephemeral_message_caption_query(&caption_query, recorder).err(),
            b"Can't parse MessageEntity: Can't find field \"type\"",
        ),
    ];
    for (method, error, message) in cases {
        let error = error.expect(method);
        assert_eq!((error.code(), error.message()), (400, message), "{method}");
    }
}

#[test]
fn a_copy_replaces_its_caption_only_where_the_request_carries_one() {
    type Case = (
        &'static str,
        Vec<(&'static [u8], &'static [u8])>,
        bool,
        Option<td_api::FormattedText>,
    );
    let cases: Vec<Case> = vec![
        (
            "no caption, beside caption entities that its reading would refuse",
            vec![(
                b"caption_entities".as_slice(),
                br#"[{"offset":0,"length":1}]"#.as_slice(),
            )],
            false,
            None,
        ),
        (
            "an empty caption",
            vec![(b"caption".as_slice(), b"".as_slice())],
            true,
            Some(td_api::FormattedText {
                text: Vec::new(),
                entities: Vec::new(),
            }),
        ),
        (
            "a caption",
            vec![
                (b"caption".as_slice(), b"a".as_slice()),
                (
                    b"caption_entities".as_slice(),
                    br#"[{"offset":0,"length":1,"type":"bold"}]"#.as_slice(),
                ),
            ],
            true,
            Some(td_api::FormattedText {
                text: b"a".to_vec(),
                entities: vec![entity(0, 1, TextEntityType::TextEntityTypeBold)],
            }),
        ),
    ];
    for (case, args, replace_caption, new_caption) in cases {
        let options =
            process_copy_message_query(&Query { args }, &mut Recorder::default()).expect(case);

        assert_eq!(
            (
                options.send_copy,
                options.replace_caption,
                options.new_caption
            ),
            (true, replace_caption, new_caption),
            "{case}"
        );
    }
}
