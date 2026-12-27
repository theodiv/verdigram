use super::*;

use crate::tdlib::documents_manager::DocumentsManager;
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

fn formatted_text(text: &[u8]) -> td_api::FormattedText {
    td_api::FormattedText {
        text: text.to_vec(),
        entities: Vec::new(),
    }
}

#[test]
fn edit_ephemeral_message_takes_a_text_past_4096_code_points() {
    let text = "ы".repeat(4097);
    let new_text = edit_ephemeral_message(
        &td(),
        dialog_id(),
        Some(td_api::InputMessageContent::InputMessageText {
            text: Some(formatted_text(text.as_bytes())),
        }),
        &mut Recorder::default(),
    )
    .expect("a text")
    .expect("the text the edit sends");

    assert_eq!(new_text.text, text.as_bytes());
}

#[test]
fn edit_ephemeral_message_sends_no_text_without_content() {
    let new_text = edit_ephemeral_message(&td(), dialog_id(), None, &mut Recorder::default())
        .expect("an edit of the reply markup");

    assert!(new_text.is_none());
}

#[test]
fn edit_ephemeral_message_caption_takes_a_blank_caption_as_empty() {
    let caption = edit_ephemeral_message_caption(
        &td(),
        dialog_id(),
        Some(formatted_text(b" \n ")),
        &mut Recorder::default(),
    )
    .expect("a caption");

    assert_eq!(
        (caption.text.as_slice(), caption.entities.as_slice()),
        (b"".as_slice(), [].as_slice())
    );
}
