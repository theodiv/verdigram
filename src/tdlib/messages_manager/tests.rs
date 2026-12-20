use super::*;

use crate::tdlib::message_content::MessageContent;
use crate::tdlib::message_entity::{MessageEntity, Type};
use crate::tdlib::option_manager::OptionManager;
use crate::tdlib::user_id::UserId;
use crate::tdlib::user_manager::UserManager;

fn td() -> Td {
    Td {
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
    )
    .expect("a text");

    let MessageContent::MessageText(message_text) = content.content;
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
        let status = process_input_message_content(&td(), dialog_id(), input_message_content)
            .expect_err(case);
        assert_eq!((status.code(), status.message()), (400, message), "{case}");
    }
}
