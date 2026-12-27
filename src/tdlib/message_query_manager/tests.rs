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

#[test]
fn edit_ephemeral_message_sends_no_text_without_content() {
    let new_text = edit_ephemeral_message(&td(), dialog_id(), None, &mut Recorder::default())
        .expect("an edit of the reply markup");

    assert!(new_text.is_none());
}
