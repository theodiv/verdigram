// Ported from td/telegram/MessagesManager.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::message_content::{InputMessageContent, get_input_message_content};
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdutils::status::Result;

// Ported from td/telegram/MessagesManager.cpp,
// MessagesManager::process_input_message_content(), for a bot's text, whose
// sending a check takes the chat's permissions to allow.
pub(crate) fn process_input_message_content(
    td: &Td,
    dialog_id: DialogId,
    input_message_content: Option<td_api::InputMessageContent>,
) -> Result<InputMessageContent> {
    // Upstream asserts CHECK(dialog_id.is_valid()) here, and reads
    // is_premium, which only stickers read.
    get_input_message_content(dialog_id, input_message_content, td)
}

#[cfg(test)]
mod tests;
