use super::*;

use crate::tdlib::documents_manager::DocumentsManager;
use crate::tdlib::message_entity::{MessageEntity, Type};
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

fn options(
    send_copy: bool,
    replace_caption: bool,
    text: &[u8],
    entities: Vec<Option<td_api::TextEntity>>,
) -> td_api::MessageCopyOptions {
    td_api::MessageCopyOptions {
        send_copy,
        replace_caption,
        new_caption: Some(td_api::FormattedText {
            text: text.to_vec(),
            entities,
        }),
    }
}

fn copy_options(options: Option<td_api::MessageCopyOptions>) -> MessageCopyOptions {
    MessageCopyOptions::get_message_copy_options(
        &td(),
        dialog_id(),
        options,
        &mut Recorder::default(),
    )
    .expect("copy options")
}

#[test]
fn get_message_copy_options_processes_a_new_caption() {
    let bold = td_api::TextEntity {
        offset: 1,
        length: 1,
        r#type: Some(td_api::TextEntityType::TextEntityTypeBold),
    };
    let copy_options = copy_options(Some(options(true, true, b" a ", vec![Some(bold)])));

    assert!(copy_options.send_copy && copy_options.replace_caption);
    assert_eq!(
        (
            copy_options.new_caption.text.as_slice(),
            copy_options.new_caption.entities.as_slice()
        ),
        (
            b"a".as_slice(),
            [MessageEntity::new(Type::Bold, 0, 1, Vec::new())].as_slice()
        )
    );
}

#[test]
fn get_message_copy_options_reads_no_caption_it_does_not_replace() {
    let cases = [
        ("no options", None),
        ("no copy", Some(options(false, true, b"a", Vec::new()))),
        (
            "a copy keeping its caption",
            Some(options(true, false, b"a", Vec::new())),
        ),
    ];
    for (case, options) in cases {
        let copy_options = copy_options(options);

        assert!(!copy_options.replace_caption, "{case}");
        assert!(copy_options.new_caption.text.is_empty(), "{case}");
    }
}

#[test]
fn is_supported_server_side_leaves_a_copy_to_the_servers_unless_its_caption_is_new() {
    let cases = [
        ("no copy", options(false, true, b"a", Vec::new()), true),
        (
            "a copy keeping its caption",
            options(true, false, b"a", Vec::new()),
            true,
        ),
        (
            "a copy with a blank caption",
            options(true, true, b" \n ", Vec::new()),
            true,
        ),
        (
            "a copy with a new caption",
            options(true, true, b"a", Vec::new()),
            false,
        ),
    ];
    for (case, options, expected) in cases {
        assert_eq!(
            copy_options(Some(options)).is_supported_server_side(),
            expected,
            "{case}"
        );
    }
}
