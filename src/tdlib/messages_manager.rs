// Ported from td/telegram/MessagesManager.h and td/telegram/MessagesManager.cpp
// of TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::message_content::{
    InputMessageContent, MessageContent, MessageText, get_input_message_content,
    get_message_content_object, get_message_content_text,
};
use crate::tdlib::message_entity::get_message_text;
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdlib::telegram_api;
use crate::tdutils::status::Result;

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

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::need_skip_bot_commands(), for a bot.
fn need_skip_bot_commands() -> bool {
    false
}

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::on_update_sent_text_message(), for a bot, its read-back.
pub(crate) fn on_update_sent_text_message(
    td: &Td,
    m: &mut Message,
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
    // Upstream builds the new content from the text and the message's media,
    // a link preview at most, and keeps the old content where the two compare
    // equal, so the content takes the new text either way.
    m.content = MessageContent::MessageText(MessageText {
        text: new_message_text,
    });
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
// MessagesManager::process_input_message_content(), for a bot's text.
pub(crate) fn process_input_message_content(
    td: &Td,
    dialog_id: DialogId,
    input_message_content: Option<td_api::InputMessageContent>,
    recorder: &mut Recorder,
) -> Result<InputMessageContent> {
    // Upstream reads is_premium here, which only stickers read, and then checks
    // the chat's permissions, which a check takes to allow the text.
    get_input_message_content(dialog_id, input_message_content, td, recorder)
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

#[cfg(test)]
mod tests;
