use super::*;

use crate::tdlib::documents_manager::DocumentsManager;
use crate::tdlib::message_content::{MessageContent, MessageText, get_message_content};
use crate::tdlib::message_entity::{FormattedText, MessageEntity, Type};
use crate::tdlib::option_manager::OptionManager;
use crate::tdlib::user_id::UserId;
use crate::tdlib::user_manager::UserManager;

fn td() -> Td {
    Td {
        documents_manager: DocumentsManager,
        option_manager: OptionManager,
        user_manager: UserManager {
            my_id: UserId::new(42),
        },
    }
}

fn dialog_id() -> DialogId {
    DialogId::from(UserId::new(1234567890))
}

fn input_message_text(
    text: &[u8],
    entities: Vec<Option<td_api::TextEntity>>,
) -> Option<td_api::InputMessageContent> {
    Some(td_api::InputMessageContent::InputMessageText {
        text: Some(td_api::FormattedText {
            text: text.to_vec(),
            entities,
        }),
    })
}

fn message(text: &[u8], entities: Vec<MessageEntity>) -> Message {
    Message::new(MessageContent::MessageText(MessageText {
        text: FormattedText {
            text: text.to_vec(),
            entities,
        },
    }))
}

fn server_bold() -> Vec<telegram_api::MessageEntity> {
    vec![telegram_api::MessageEntity::MessageEntityBold {
        offset: 0,
        length: 1,
    }]
}

fn text_and_entities(text: &FormattedText) -> (&[u8], &[MessageEntity]) {
    (text.text.as_slice(), text.entities.as_slice())
}

#[test]
fn parse_telegram_api_message_reads_the_caption_back_with_the_servers_entities() {
    let message_info = parse_telegram_api_message(
        &td(),
        telegram_api::Message::Message {
            message: b"ab".to_vec(),
            media: Some(telegram_api::MessageMedia::MessageMediaPhoto),
            entities: server_bold(),
        },
        &mut Recorder::default(),
    );

    assert!(matches!(
        message_info.content,
        MessageContent::MessagePhoto(_)
    ));
    let caption = get_message_content_text(&message_info.content).expect("a caption");
    assert_eq!(
        text_and_entities(caption),
        (
            b"ab".as_slice(),
            [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
        )
    );
}

#[test]
fn parse_ephemeral_message_reads_the_caption_back_with_the_servers_entities() {
    let message_info = parse_ephemeral_message(
        &td(),
        telegram_api::EphemeralMessage::EphemeralMessage {
            message: b"ab".to_vec(),
            entities: server_bold(),
            media: Some(telegram_api::MessageMedia::MessageMediaPhoto),
        },
        &mut Recorder::default(),
    );

    assert!(matches!(
        message_info.content,
        MessageContent::MessagePhoto(_)
    ));
    let caption = get_message_content_text(&message_info.content).expect("a caption");
    assert_eq!(
        text_and_entities(caption),
        (
            b"ab".as_slice(),
            [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
        )
    );
}

#[test]
fn on_update_sent_text_message_reads_the_text_back_with_the_servers_entities() {
    let mut m = message(b"ab", vec![]);
    on_update_sent_text_message(&td(), &mut m, None, server_bold(), &mut Recorder::default());
    let text = get_message_content_text(&m.content).expect("a text");
    assert_eq!(
        text_and_entities(text),
        (
            b"ab".as_slice(),
            [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
        )
    );
}

#[test]
fn on_update_sent_text_message_keeps_the_text_when_the_answer_holds_other_media() {
    let mut m = message(b"ab", vec![]);
    on_update_sent_text_message(
        &td(),
        &mut m,
        Some(telegram_api::MessageMedia::MessageMediaPhoto),
        server_bold(),
        &mut Recorder::default(),
    );

    assert!(matches!(m.content, MessageContent::MessageText(_)));
    let text = get_message_content_text(&m.content).expect("a text");
    assert_eq!(text_and_entities(text), (b"ab".as_slice(), [].as_slice()));
}

#[test]
fn on_update_sent_text_message_leaves_a_content_that_is_no_text() {
    let content = process_input_message_content(
        &td(),
        dialog_id(),
        Some(td_api::InputMessageContent::InputMessagePhoto {
            caption: Some(td_api::FormattedText {
                text: b"a".to_vec(),
                entities: Vec::new(),
            }),
        }),
        &mut Recorder::default(),
    )
    .expect("a photo");
    let mut m = Message::new(content.content);

    on_update_sent_text_message(&td(), &mut m, None, server_bold(), &mut Recorder::default());

    assert!(matches!(m.content, MessageContent::MessagePhoto(_)));
    let caption = get_message_content_text(&m.content).expect("a caption");
    assert_eq!(text_and_entities(caption), (b"a".as_slice(), [].as_slice()));
}

#[test]
fn get_message_object_keeps_the_bot_commands_of_a_bots_text() {
    let m = message(
        b"/start",
        vec![MessageEntity::new(Type::BotCommand, 0, 6, Vec::new())],
    );
    assert_eq!(
        get_message_object(&td(), &m),
        td_api::Message {
            content: Some(td_api::MessageContent::MessageText {
                text: Some(td_api::FormattedText {
                    text: b"/start".to_vec(),
                    entities: vec![Some(td_api::TextEntity {
                        offset: 0,
                        length: 6,
                        r#type: Some(td_api::TextEntityType::TextEntityTypeBotCommand),
                    })],
                }),
            }),
        }
    );
}

#[test]
fn process_input_message_content_keeps_the_fixed_text_and_its_entities() {
    let bold = td_api::TextEntity {
        offset: 2,
        length: 2,
        r#type: Some(td_api::TextEntityType::TextEntityTypeBold),
    };
    let content = process_input_message_content(
        &td(),
        dialog_id(),
        input_message_text(b"  ab  ", vec![Some(bold)]),
        &mut Recorder::default(),
    )
    .expect("a text");

    let MessageContent::MessageText(message_text) = content.content else {
        panic!("a text's content");
    };
    assert_eq!(message_text.text.text, b"ab");
    assert_eq!(
        message_text.text.entities,
        [MessageEntity::new(Type::Bold, 0, 2, Vec::new())]
    );
}

#[test]
fn process_input_message_content_takes_a_text_up_to_4096_characters() {
    let cases: &[(&str, &str, usize)] = &[
        ("4096 two-byte characters", "ы", 4096),
        ("4096 characters of two UTF-16 code units", "😀", 4096),
    ];
    for (case, character, count) in cases {
        let text = character.repeat(*count);
        process_input_message_content(
            &td(),
            dialog_id(),
            input_message_text(text.as_bytes(), vec![]),
            &mut Recorder::default(),
        )
        .expect(case);
    }
}

#[test]
fn process_input_message_content_refuses_with_the_pinned_codes_message() {
    let long_text = "ы".repeat(4097);
    let cases = vec![
        (
            "no content",
            None,
            b"Input message content must be non-empty".as_slice(),
        ),
        (
            "no text",
            Some(td_api::InputMessageContent::InputMessageText { text: None }),
            b"Text must be non-empty".as_slice(),
        ),
        (
            "4097 characters",
            input_message_text(long_text.as_bytes(), vec![]),
            b"Message is too long".as_slice(),
        ),
    ];
    for (case, input_message_content, message) in cases {
        let status = process_input_message_content(
            &td(),
            dialog_id(),
            input_message_content,
            &mut Recorder::default(),
        )
        .expect_err(case);
        assert_eq!((status.code(), status.message()), (400, message), "{case}");
    }
}

#[test]
fn edit_message_text_refuses_no_content_or_a_content_that_is_no_text() {
    let cases = [
        (
            "no content",
            None,
            b"Can't edit message without new content".as_slice(),
        ),
        (
            "a photo",
            Some(td_api::InputMessageContent::InputMessagePhoto {
                caption: Some(td_api::FormattedText {
                    text: b"a".to_vec(),
                    entities: Vec::new(),
                }),
            }),
            b"Input message content type must be inputMessageText or inputMessageRichMessage"
                .as_slice(),
        ),
    ];
    for (case, input_message_content, message) in cases {
        let status = edit_message_text(
            &td(),
            dialog_id(),
            input_message_content,
            &mut Recorder::default(),
        )
        .expect_err(case);
        assert_eq!((status.code(), status.message()), (400, message), "{case}");
    }
}

#[test]
fn edit_message_text_takes_a_text_past_4096_code_points() {
    let text = "ы".repeat(4097);
    let new_text = edit_message_text(
        &td(),
        dialog_id(),
        input_message_text(text.as_bytes(), vec![]),
        &mut Recorder::default(),
    )
    .expect("a text");

    assert_eq!(new_text.text, text.as_bytes());
}

#[test]
fn edit_message_caption_takes_a_blank_caption_as_empty() {
    let caption = edit_message_caption(
        &td(),
        dialog_id(),
        Some(td_api::FormattedText {
            text: b" \n ".to_vec(),
            entities: Vec::new(),
        }),
        &mut Recorder::default(),
    )
    .expect("a caption");

    assert_eq!(text_and_entities(&caption), (b"".as_slice(), [].as_slice()));
}

#[test]
fn a_bots_message_admits_no_media_timestamp() {
    assert_eq!(get_message_max_media_timestamp(&message(b"a", vec![])), -1);
}

fn copied_photo() -> MessageContent {
    get_message_content(
        &td(),
        FormattedText {
            text: b"old".to_vec(),
            entities: Vec::new(),
        },
        Some(telegram_api::MessageMedia::MessageMediaPhoto),
    )
}

fn copy_options(send_copy: bool, new_caption: &[u8]) -> MessageCopyOptions {
    MessageCopyOptions {
        send_copy,
        replace_caption: send_copy,
        new_caption: FormattedText {
            text: new_caption.to_vec(),
            entities: Vec::new(),
        },
    }
}

#[test]
fn get_forwarded_messages_leaves_a_copy_with_an_empty_caption_to_the_servers() {
    let forwarded = get_forwarded_messages(&[copied_photo()], vec![copy_options(true, b"")]);

    assert!(forwarded.copied_messages.is_empty());
    let [server_copy] = forwarded.forwarded_message_contents.as_slice() else {
        panic!("one server copy");
    };
    assert_eq!(server_copy.dup_type, MessageContentDupType::ServerCopy);
    assert!(forwarded.drop_media_captions);
}

#[test]
fn get_forwarded_messages_copies_a_message_with_a_new_caption_itself() {
    let forwarded = get_forwarded_messages(&[copied_photo()], vec![copy_options(true, b"a")]);

    assert!(forwarded.forwarded_message_contents.is_empty());
    let [copy] = forwarded.copied_messages.as_slice() else {
        panic!("one local copy");
    };
    assert_eq!(
        get_message_content_text(&copy.content).map(|caption| caption.text.as_slice()),
        Some(b"a".as_slice())
    );
    assert!(!forwarded.drop_media_captions);
}

#[test]
fn get_forwarded_messages_forwards_a_message_it_does_not_copy() {
    let forwarded = get_forwarded_messages(&[copied_photo()], vec![copy_options(false, b"")]);

    assert!(forwarded.copied_messages.is_empty());
    let [forward] = forwarded.forwarded_message_contents.as_slice() else {
        panic!("one forward");
    };
    assert_eq!(forward.dup_type, MessageContentDupType::Forward);
    assert_eq!(
        get_message_content_text(&forward.content).map(|caption| caption.text.as_slice()),
        Some(b"old".as_slice())
    );
    assert!(!forwarded.drop_media_captions);
}

#[test]
fn get_forwarded_messages_skips_a_content_it_cannot_copy() {
    let paid_media = get_message_content(
        &td(),
        FormattedText::default(),
        Some(telegram_api::MessageMedia::MessageMediaPaidMedia),
    );
    let forwarded = get_forwarded_messages(&[paid_media], vec![copy_options(true, b"a")]);

    assert!(forwarded.copied_messages.is_empty());
    assert!(forwarded.forwarded_message_contents.is_empty());
}
