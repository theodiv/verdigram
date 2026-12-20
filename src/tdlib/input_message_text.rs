// Ported from td/telegram/InputMessageText.h and
// td/telegram/InputMessageText.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::message_entity::{FormattedText, get_formatted_text};
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdutils::status::Result;

// Ported from td/telegram/InputMessageText.h, InputMessageText, with the text
// alone, the one field the port's inputMessageText carries.
pub(crate) struct InputMessageText {
    pub(crate) text: FormattedText,
}

// Ported from td/telegram/InputMessageText.cpp, process_input_message_text(),
// for a bot.
pub(crate) fn process_input_message_text(
    td: &Td,
    dialog_id: DialogId,
    input_message_content: td_api::InputMessageContent,
    for_draft: bool,
) -> Result<InputMessageText> {
    // Upstream asserts here that the content is an inputMessageText.
    let td_api::InputMessageContent::InputMessageText { text } = input_message_content;
    // Upstream reads the link preview options here, which the port's
    // inputMessageText does not carry, so only a draft's text may be empty.
    let text = get_formatted_text(td, dialog_id, text, for_draft, for_draft, None)?;
    // Upstream finds the URL to preview in a secret chat's text here, and a bot
    // has no secret chats.
    Ok(InputMessageText { text })
}
