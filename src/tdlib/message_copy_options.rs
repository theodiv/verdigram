// Ported from td/telegram/MessageCopyOptions.h and
// td/telegram/MessageCopyOptions.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::message_entity::{FormattedText, get_formatted_text};
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdutils::status::Result;

// Ported from td/telegram/MessageCopyOptions.h, MessageCopyOptions, without
// new_invert_media, input_reply_to, and reply_markup.
#[derive(Default)]
pub(crate) struct MessageCopyOptions {
    pub(crate) send_copy: bool,
    pub(crate) replace_caption: bool,
    pub(crate) new_caption: FormattedText,
}

impl MessageCopyOptions {
    // Ported from td/telegram/MessageCopyOptions.cpp,
    // MessageCopyOptions::is_supported_server_side().
    pub(crate) fn is_supported_server_side(&self) -> bool {
        if !self.send_copy {
            return true;
        }
        if self.replace_caption && !self.new_caption.is_empty() {
            return false;
        }
        true
    }

    // Ported from td/telegram/MessageCopyOptions.cpp,
    // MessageCopyOptions::get_message_copy_options(), for a bot.
    pub(crate) fn get_message_copy_options(
        td: &Td,
        dialog_id: DialogId,
        options: Option<td_api::MessageCopyOptions>,
        recorder: &mut Recorder,
    ) -> Result<Self> {
        let Some(options) = options.filter(|options| options.send_copy) else {
            return Ok(Self::default());
        };
        let mut result = Self {
            send_copy: true,
            replace_caption: options.replace_caption,
            ..Self::default()
        };
        if result.replace_caption {
            result.new_caption = get_formatted_text(
                td,
                dialog_id,
                options.new_caption,
                true,
                false,
                None,
                recorder,
            )?;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
