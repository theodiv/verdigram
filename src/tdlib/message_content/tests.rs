use super::*;

use crate::tdlib::documents_manager::DocumentsManager;
use crate::tdlib::message_entity::{MessageEntity, Type};
use crate::tdlib::option_manager::OptionManager;
use crate::tdlib::telegram_api::DocumentAttribute::{
    DocumentAttributeAnimated, DocumentAttributeAudio, DocumentAttributeVideo,
};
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

fn caption(
    text: &[u8],
    entities: Vec<Option<td_api::TextEntity>>,
) -> Option<td_api::FormattedText> {
    Some(td_api::FormattedText {
        text: text.to_vec(),
        entities,
    })
}

fn bold_text() -> FormattedText {
    FormattedText {
        text: b"a".to_vec(),
        entities: vec![MessageEntity::new(Type::Bold, 0, 1, Vec::new())],
    }
}

fn bold(offset: i32, length: i32) -> Option<td_api::TextEntity> {
    Some(td_api::TextEntity {
        offset,
        length,
        r#type: Some(td_api::TextEntityType::TextEntityTypeBold),
    })
}

fn captioned_media(
    caption: impl Fn() -> Option<td_api::FormattedText>,
) -> [(td_api::InputMessageContent, &'static str); 9] {
    [
        (
            td_api::InputMessageContent::InputMessageAnimation { caption: caption() },
            "animation",
        ),
        (
            td_api::InputMessageContent::InputMessageAudio { caption: caption() },
            "audio",
        ),
        (
            td_api::InputMessageContent::InputMessageDocument { caption: caption() },
            "document",
        ),
        (
            td_api::InputMessageContent::InputMessagePaidMedia { caption: caption() },
            "paid media",
        ),
        (
            td_api::InputMessageContent::InputMessagePhoto { caption: caption() },
            "photo",
        ),
        (
            td_api::InputMessageContent::InputMessageVideo { caption: caption() },
            "video",
        ),
        (
            td_api::InputMessageContent::InputMessageVoiceNote { caption: caption() },
            "voice note",
        ),
        (
            td_api::InputMessageContent::InputMessageWidget { caption: caption() },
            "widget",
        ),
        (
            td_api::InputMessageContent::InputMessageSharedWidget { caption: caption() },
            "widget",
        ),
    ]
}

fn kind(content: &MessageContent) -> &'static str {
    match content {
        MessageContent::MessageText(_) => "text",
        MessageContent::MessageAnimation(_) => "animation",
        MessageContent::MessageAudio(_) => "audio",
        MessageContent::MessageDocument(_) => "document",
        MessageContent::MessagePhoto(_) => "photo",
        MessageContent::MessageVideo(_) => "video",
        MessageContent::MessageVoiceNote(_) => "voice note",
        MessageContent::MessagePaidMedia(_) => "paid media",
        MessageContent::MessageWidget(_) => "widget",
    }
}

#[test]
fn get_input_message_content_gives_each_captioned_media_its_processed_caption() {
    for (input, expected_kind) in captioned_media(|| caption(b" a ", vec![bold(1, 1)])) {
        let content =
            get_input_message_content(dialog_id(), Some(input), &td(), &mut Recorder::default())
                .expect(expected_kind);

        assert_eq!(kind(&content.content), expected_kind);
        let text = get_message_content_text(&content.content).expect(expected_kind);
        assert_eq!(
            (text.text.as_slice(), text.entities.as_slice()),
            (
                b"a".as_slice(),
                [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
            ),
            "{expected_kind}"
        );
    }
}

#[test]
fn get_input_message_content_refuses_a_caption_past_1024_code_points() {
    let photo = |text: &[u8]| {
        Some(td_api::InputMessageContent::InputMessagePhoto {
            caption: caption(text, Vec::new()),
        })
    };

    let status = get_input_message_content(
        dialog_id(),
        photo(&[b'x'; 1025]),
        &td(),
        &mut Recorder::default(),
    )
    .expect_err("1,025 code points");
    assert_eq!(
        (status.code(), status.message()),
        (400, b"Message caption is too long".as_slice())
    );

    // 1,024 four-byte characters are 2,048 UTF-16 code units.
    let emoji = "\u{1F600}".repeat(1024);
    let content = get_input_message_content(
        dialog_id(),
        photo(emoji.as_bytes()),
        &td(),
        &mut Recorder::default(),
    )
    .expect("1,024 code points");
    assert_eq!(
        get_message_content_text(&content.content).map(|text| text.text.as_slice()),
        Some(emoji.as_bytes())
    );
}

#[test]
fn get_input_message_content_takes_an_absent_empty_or_blank_caption_as_empty() {
    for (case, caption) in [
        ("absent", None),
        ("empty", caption(b"", Vec::new())),
        ("blank", caption(b" \n ", vec![bold(0, 3)])),
    ] {
        let content = get_input_message_content(
            dialog_id(),
            Some(td_api::InputMessageContent::InputMessageDocument { caption }),
            &td(),
            &mut Recorder::default(),
        )
        .expect(case);

        let text = get_message_content_text(&content.content).expect(case);
        assert_eq!(
            (text.text.as_slice(), text.entities.as_slice()),
            (b"".as_slice(), [].as_slice()),
            "{case}"
        );
    }
}

#[test]
fn get_message_content_gives_each_medias_content_the_text_as_its_caption() {
    let document = |attributes| {
        Some(telegram_api::MessageMedia::MessageMediaDocument {
            document: telegram_api::Document::Document { attributes },
        })
    };
    let cases = [
        ("photo", Some(telegram_api::MessageMedia::MessageMediaPhoto)),
        (
            "animation",
            document(vec![DocumentAttributeAnimated, DocumentAttributeVideo]),
        ),
        (
            "audio",
            document(vec![DocumentAttributeAudio { voice: false }]),
        ),
        ("document", document(vec![])),
        ("video", document(vec![DocumentAttributeVideo])),
        (
            "voice note",
            document(vec![DocumentAttributeAudio { voice: true }]),
        ),
        (
            "paid media",
            Some(telegram_api::MessageMedia::MessageMediaPaidMedia),
        ),
        (
            "widget",
            Some(telegram_api::MessageMedia::MessageMediaWidget),
        ),
    ];

    for (expected_kind, media) in cases {
        let content = get_message_content(&td(), bold_text(), media);

        assert_eq!(kind(&content), expected_kind);
        let caption = get_message_content_caption(&content).expect(expected_kind);
        assert_eq!(
            (caption.text.as_slice(), caption.entities.as_slice()),
            (
                b"a".as_slice(),
                [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
            ),
            "{expected_kind}"
        );
    }
}

#[test]
fn get_message_content_reads_a_message_without_media_as_a_text() {
    let content = get_message_content(&td(), bold_text(), None);

    assert_eq!(kind(&content), "text");
    let text = get_message_content_text(&content).expect("a text");
    assert_eq!(
        (text.text.as_slice(), text.entities.as_slice()),
        (
            b"a".as_slice(),
            [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
        )
    );
}

fn old_caption() -> FormattedText {
    FormattedText {
        text: b"old".to_vec(),
        entities: Vec::new(),
    }
}

fn copy_options(replace_caption: bool) -> MessageCopyOptions {
    MessageCopyOptions {
        send_copy: true,
        replace_caption,
        new_caption: bold_text(),
    }
}

fn caption_text(content: &MessageContent) -> Option<&[u8]> {
    get_message_content_text(content).map(|text| text.text.as_slice())
}

#[test]
fn dup_message_content_gives_a_copy_of_each_media_its_new_caption() {
    let copyable_media = || {
        [
            MessageContent::MessageAnimation(MessageAnimation {
                caption: old_caption(),
            }),
            MessageContent::MessageAudio(MessageAudio {
                caption: old_caption(),
            }),
            MessageContent::MessageDocument(MessageDocument {
                caption: old_caption(),
            }),
            MessageContent::MessagePhoto(MessagePhoto {
                caption: old_caption(),
            }),
            MessageContent::MessageVideo(MessageVideo {
                caption: old_caption(),
            }),
            MessageContent::MessageVoiceNote(MessageVoiceNote {
                caption: old_caption(),
            }),
        ]
    };
    for r#type in [
        MessageContentDupType::Copy,
        MessageContentDupType::ServerCopy,
    ] {
        for content in copyable_media() {
            let case = format!("{} as {type:?}", kind(&content));
            let copy = dup_message_content(&content, r#type, copy_options(true)).expect(&case);

            assert_eq!(kind(&copy), kind(&content), "{case}");
            let caption = get_message_content_caption(&copy).expect(&case);
            assert_eq!(
                (caption.text.as_slice(), caption.entities.as_slice()),
                (
                    b"a".as_slice(),
                    [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
                ),
                "{case}"
            );
        }
    }
}

#[test]
fn dup_message_content_keeps_the_caption_of_a_copy_that_does_not_replace_it() {
    let content = MessageContent::MessagePhoto(MessagePhoto {
        caption: old_caption(),
    });
    let copy = dup_message_content(&content, MessageContentDupType::Copy, copy_options(false))
        .expect("a copy");

    assert_eq!(caption_text(&copy), Some(b"old".as_slice()));
}

#[test]
fn dup_message_content_copies_no_paid_media_or_widget_but_forwards_them() {
    let contents = || {
        [
            MessageContent::MessagePaidMedia(MessagePaidMedia {
                caption: old_caption(),
            }),
            MessageContent::MessageWidget(MessageWidget {
                caption: old_caption(),
            }),
        ]
    };
    for r#type in [
        MessageContentDupType::Copy,
        MessageContentDupType::ServerCopy,
    ] {
        for content in contents() {
            assert!(
                dup_message_content(&content, r#type, copy_options(true)).is_none(),
                "{} as {type:?}",
                kind(&content)
            );
        }
    }
    for content in contents() {
        let case = kind(&content);
        let forward = dup_message_content(
            &content,
            MessageContentDupType::Forward,
            MessageCopyOptions::default(),
        )
        .expect(case);
        assert_eq!(caption_text(&forward), Some(b"old".as_slice()), "{case}");
    }
}

#[test]
fn dup_message_content_keeps_a_copied_texts_text() {
    let content = MessageContent::MessageText(MessageText {
        text: old_caption(),
    });
    let copy = dup_message_content(&content, MessageContentDupType::Copy, copy_options(true))
        .expect("a copy");

    assert_eq!(caption_text(&copy), Some(b"old".as_slice()));
}

#[test]
fn get_message_content_object_writes_each_captioned_medias_caption() {
    let text = bold_text;
    let object = || caption(b"a", vec![bold(0, 1)]);
    let cases = [
        (
            MessageContent::MessageAnimation(MessageAnimation { caption: text() }),
            td_api::MessageContent::MessageAnimation { caption: object() },
        ),
        (
            MessageContent::MessageAudio(MessageAudio { caption: text() }),
            td_api::MessageContent::MessageAudio { caption: object() },
        ),
        (
            MessageContent::MessageDocument(MessageDocument { caption: text() }),
            td_api::MessageContent::MessageDocument { caption: object() },
        ),
        (
            MessageContent::MessagePhoto(MessagePhoto { caption: text() }),
            td_api::MessageContent::MessagePhoto { caption: object() },
        ),
        (
            MessageContent::MessageVideo(MessageVideo { caption: text() }),
            td_api::MessageContent::MessageVideo { caption: object() },
        ),
        (
            MessageContent::MessageVoiceNote(MessageVoiceNote { caption: text() }),
            td_api::MessageContent::MessageVoiceNote { caption: object() },
        ),
        (
            MessageContent::MessagePaidMedia(MessagePaidMedia { caption: text() }),
            td_api::MessageContent::MessagePaidMedia { caption: object() },
        ),
        (
            MessageContent::MessageWidget(MessageWidget { caption: text() }),
            td_api::MessageContent::MessageWidget { caption: object() },
        ),
    ];

    for (content, object) in cases {
        assert_eq!(
            get_message_content_object(&content, &td(), false, -1),
            object,
            "{}",
            kind(&content)
        );
    }
}

#[test]
fn get_message_content_caption_finds_none_in_a_text() {
    let content = MessageContent::MessageText(MessageText {
        text: FormattedText {
            text: b"a".to_vec(),
            entities: Vec::new(),
        },
    });

    assert!(get_message_content_caption(&content).is_none());
}
