// Ported from td/telegram/MessagesManager.h and td/telegram/MessagesManager.cpp
// of TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::input_message_text::process_input_message_text;
use crate::tdlib::message_content::{
    InputMessageContent, MessageContent, dup_message_content, get_input_message_content,
    get_message_content, get_message_content_object, get_message_content_text,
};
use crate::tdlib::message_content_dup_type::MessageContentDupType;
use crate::tdlib::message_copy_options::MessageCopyOptions;
use crate::tdlib::message_entity::{FormattedText, get_formatted_text, get_message_text};
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdlib::telegram_api;
use crate::tdutils::status::{Result, Status};

// Ported from td/telegram/MessagesManager.h, MessagesManager::MessageInfo, with
// its content alone.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no check reads a message back through it")
)]
pub(crate) struct MessageInfo {
    pub(crate) content: MessageContent,
}

// Ported from td/telegram/MessagesManager.h, MessagesManager::Message, with
// its bounds of media timestamps and its content alone.
pub(crate) struct Message {
    max_reply_media_timestamp: i32,
    max_own_media_timestamp: i32,
    pub(crate) content: MessageContent,
}

impl Message {
    // Ported from td/telegram/MessagesManager.h, MessagesManager::Message, its
    // member initializers.
    pub(crate) fn new(content: MessageContent) -> Self {
        // Upstream's updates of these bounds do nothing for a bot, so a bot's
        // message keeps them.
        Self {
            max_reply_media_timestamp: -1,
            max_own_media_timestamp: -2,
            content,
        }
    }
}

// Ported from td/telegram/MessagesManager.h,
// MessagesManager::ForwardedMessages::CopiedMessage, with its content alone.
#[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
pub(crate) struct CopiedMessage {
    pub(crate) content: MessageContent,
}

// Ported from td/telegram/MessagesManager.h,
// MessagesManager::ForwardedMessages::ForwardedMessageContent, with its content
// and its dup type alone.
#[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
pub(crate) struct ForwardedMessageContent {
    pub(crate) content: MessageContent,
    pub(crate) dup_type: MessageContentDupType,
}

// Ported from td/telegram/MessagesManager.h,
// MessagesManager::ForwardedMessages, with copied_messages,
// forwarded_message_contents, and drop_media_captions alone.
#[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
pub(crate) struct ForwardedMessages {
    pub(crate) copied_messages: Vec<CopiedMessage>,
    pub(crate) forwarded_message_contents: Vec<ForwardedMessageContent>,
    pub(crate) drop_media_captions: bool,
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::need_skip_bot_commands(), for a bot.
fn need_skip_bot_commands() -> bool {
    false
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::parse_telegram_api_message(), for a bot, a message's
// content.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no check reads a message back through it")
)]
pub(crate) fn parse_telegram_api_message(
    td: &Td,
    message_ptr: telegram_api::Message,
    recorder: &mut Recorder,
) -> MessageInfo {
    let telegram_api::Message::Message {
        message,
        media,
        entities,
    } = message_ptr;
    MessageInfo {
        content: get_message_content(
            td,
            get_message_text(
                Some(&td.user_manager),
                message,
                entities,
                true,
                true,
                recorder,
            ),
            media,
        ),
    }
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::parse_ephemeral_message(), for a bot, a message's content.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no check reads a message back through it")
)]
pub(crate) fn parse_ephemeral_message(
    td: &Td,
    message: telegram_api::EphemeralMessage,
    recorder: &mut Recorder,
) -> MessageInfo {
    let telegram_api::EphemeralMessage::EphemeralMessage {
        message,
        entities,
        media,
    } = message;
    MessageInfo {
        content: get_message_content(
            td,
            get_message_text(
                Some(&td.user_manager),
                message,
                entities,
                true,
                true,
                recorder,
            ),
            media,
        ),
    }
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::on_update_sent_text_message(), for a bot, its read-back.
pub(crate) fn on_update_sent_text_message(
    td: &Td,
    m: &mut Message,
    message_media: Option<telegram_api::MessageMedia>,
    entities: Vec<telegram_api::MessageEntity>,
    recorder: &mut Recorder,
) {
    if !matches!(m.content, MessageContent::MessageText(_)) {
        return;
    }

    let Some(old_message_text) = get_message_content_text(&m.content) else {
        return;
    };
    let new_message_text = get_message_text(
        Some(&td.user_manager),
        old_message_text.text.clone(),
        entities,
        true,
        true,
        recorder,
    );
    let new_content = get_message_content(td, new_message_text, message_media);
    if !matches!(new_content, MessageContent::MessageText(_)) {
        return;
    }

    // Upstream keeps the old content where the two compare equal, so the
    // content takes the new text either way.
    m.content = new_content;
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::get_message_message_content_object().
fn get_message_message_content_object(td: &Td, m: &Message) -> td_api::MessageContent {
    get_message_content_object(
        &m.content,
        td,
        need_skip_bot_commands(),
        get_message_max_media_timestamp(m),
    )
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::get_message_object(DialogId dialog_id, const Message *m,
//     const char *source), its content.
pub(crate) fn get_message_object(td: &Td, m: &Message) -> td_api::Message {
    let content = get_message_message_content_object(td, m);
    td_api::Message {
        content: Some(content),
    }
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::process_input_message_content(), for a bot's text and each
// captioned media.
pub(crate) fn process_input_message_content(
    td: &Td,
    dialog_id: DialogId,
    input_message_content: Option<td_api::InputMessageContent>,
    recorder: &mut Recorder,
) -> Result<InputMessageContent> {
    // Upstream reads is_premium here, which only stickers read, and then checks
    // the chat's permissions, which a check takes as granted.
    get_input_message_content(dialog_id, input_message_content, td, recorder)
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::edit_message_text(), for a bot, the text its query sends.
#[cfg_attr(not(test), expect(dead_code, reason = "no check edits a message yet"))]
pub(crate) fn edit_message_text(
    td: &Td,
    dialog_id: DialogId,
    input_message_content: Option<td_api::InputMessageContent>,
    recorder: &mut Recorder,
) -> Result<FormattedText> {
    let Some(input_message_content) = input_message_content else {
        return Err(Status::error(400, "Can't edit message without new content"));
    };
    match input_message_content {
        td_api::InputMessageContent::InputMessageText { .. } => {}
        td_api::InputMessageContent::InputMessageAnimation { .. }
        | td_api::InputMessageContent::InputMessageAudio { .. }
        | td_api::InputMessageContent::InputMessageDocument { .. }
        | td_api::InputMessageContent::InputMessagePaidMedia { .. }
        | td_api::InputMessageContent::InputMessagePhoto { .. }
        | td_api::InputMessageContent::InputMessageVideo { .. }
        | td_api::InputMessageContent::InputMessageVoiceNote { .. }
        | td_api::InputMessageContent::InputMessageWidget { .. }
        | td_api::InputMessageContent::InputMessageSharedWidget { .. } => {
            return Err(Status::error(
                400,
                "Input message content type must be inputMessageText or inputMessageRichMessage",
            ));
        }
    }

    let input_message_text =
        process_input_message_text(td, dialog_id, input_message_content, false, recorder)?;
    Ok(input_message_text.text)
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::edit_message_caption(), for a bot, the caption its query
// sends, without the caption's position.
#[cfg_attr(not(test), expect(dead_code, reason = "no check edits a message yet"))]
pub(crate) fn edit_message_caption(
    td: &Td,
    dialog_id: DialogId,
    input_caption: Option<td_api::FormattedText>,
    recorder: &mut Recorder,
) -> Result<FormattedText> {
    get_formatted_text(td, dialog_id, input_caption, true, false, None, recorder)
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::get_message_max_media_timestamp().
fn get_message_max_media_timestamp(m: &Message) -> i32 {
    if m.max_own_media_timestamp >= 0 {
        m.max_own_media_timestamp
    } else {
        m.max_reply_media_timestamp
    }
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::get_forwarded_messages(), its copy of each message's
// content.
#[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
pub(crate) fn get_forwarded_messages(
    contents: &[MessageContent],
    copy_options: Vec<MessageCopyOptions>,
) -> ForwardedMessages {
    let mut can_use_server_forward = true;
    for copy_option in &copy_options {
        if !copy_option.is_supported_server_side() {
            can_use_server_forward = false;
            break;
        }
    }

    let mut result = ForwardedMessages {
        copied_messages: Vec::new(),
        forwarded_message_contents: Vec::new(),
        drop_media_captions: can_use_server_forward
            && copy_options
                .first()
                .is_some_and(|copy_option| copy_option.replace_caption),
    };
    for (content, copy_option) in contents.iter().zip(copy_options) {
        // A message on Telegram's servers can be forwarded, a bot has no secret
        // chats, and no content the port holds is a dice.
        let need_copy = copy_option.send_copy;
        let is_local_copy = need_copy && !can_use_server_forward;
        let r#type = if need_copy {
            if is_local_copy {
                MessageContentDupType::Copy
            } else {
                MessageContentDupType::ServerCopy
            }
        } else {
            MessageContentDupType::Forward
        };
        let Some(content) = dup_message_content(content, r#type, copy_option) else {
            continue;
        };

        if is_local_copy {
            result.copied_messages.push(CopiedMessage { content });
        } else {
            result
                .forwarded_message_contents
                .push(ForwardedMessageContent {
                    content,
                    dup_type: r#type,
                });
        }
    }
    result
}

#[cfg(test)]
mod tests;
