// Ported from td/telegram/MessageQueryManager.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::input_message_text::process_input_message_text;
use crate::tdlib::message_entity::{FormattedText, get_formatted_text};
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdutils::status::Result;

// Ported from td/telegram/MessageQueryManager.cpp,
// MessageQueryManager::edit_ephemeral_message(), for a bot, the text its query
// sends, without a media.
pub(crate) fn edit_ephemeral_message(
    td: &Td,
    dialog_id: DialogId,
    input_message_content: Option<td_api::InputMessageContent>,
    recorder: &mut Recorder,
) -> Result<Option<FormattedText>> {
    let Some(input_message_content) = input_message_content else {
        return Ok(None);
    };
    match input_message_content {
        td_api::InputMessageContent::InputMessageText { .. } => {
            let input_message_text =
                process_input_message_text(td, dialog_id, input_message_content, false, recorder)?;
            Ok(Some(input_message_text.text))
        }
        // Upstream uploads and sends a media here, which the server's text edit
        // never carries.
        td_api::InputMessageContent::InputMessageAnimation { .. }
        | td_api::InputMessageContent::InputMessageAudio { .. }
        | td_api::InputMessageContent::InputMessageDocument { .. }
        | td_api::InputMessageContent::InputMessagePaidMedia { .. }
        | td_api::InputMessageContent::InputMessagePhoto { .. }
        | td_api::InputMessageContent::InputMessageVideo { .. }
        | td_api::InputMessageContent::InputMessageVoiceNote { .. }
        | td_api::InputMessageContent::InputMessageWidget { .. }
        | td_api::InputMessageContent::InputMessageSharedWidget { .. } => Ok(None),
    }
}

// Ported from td/telegram/MessageQueryManager.cpp,
// MessageQueryManager::edit_ephemeral_message_caption(), for a bot, the caption
// its query sends, without the caption's position.
pub(crate) fn edit_ephemeral_message_caption(
    td: &Td,
    dialog_id: DialogId,
    input_caption: Option<td_api::FormattedText>,
    recorder: &mut Recorder,
) -> Result<FormattedText> {
    get_formatted_text(td, dialog_id, input_caption, true, false, None, recorder)
}

#[cfg(test)]
mod tests;
