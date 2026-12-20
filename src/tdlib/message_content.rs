// Ported from td/telegram/MessageContent.h and td/telegram/MessageContent.cpp
// of TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::input_message_text::process_input_message_text;
use crate::tdlib::message_entity::{FormattedText, get_formatted_text, get_formatted_text_object};
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdutils::status::{Result, Status};
use crate::tdutils::utf8::utf8_length;

// Ported from td/telegram/MessageContent.h, MessageContent, with a text alone
// of the contents that derive from it.
#[derive(Debug)]
pub(crate) enum MessageContent {
    MessageText(MessageText),
}

// Ported from td/telegram/MessageContent.h, InputMessageContent, with the
// content alone, since a text keeps the other fields at their defaults.
#[derive(Debug)]
pub(crate) struct InputMessageContent {
    pub(crate) content: MessageContent,
}

// Ported from td/telegram/MessageContent.cpp, MessageText, with the text alone,
// the one field a bot's InputMessageText gives it.
#[derive(Debug)]
pub(crate) struct MessageText {
    pub(crate) text: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, extract_input_caption(), for a
// text, which has no caption.
fn extract_input_caption(
    input_message_content: &mut td_api::InputMessageContent,
) -> Option<td_api::FormattedText> {
    match input_message_content {
        td_api::InputMessageContent::InputMessageText { .. } => None,
    }
}

// Ported from td/telegram/MessageContent.cpp, create_input_message_content(),
// for a bot's text, which reads none of the caption, file, thumbnail, stickers,
// or premium status its caller passes.
fn create_input_message_content(
    dialog_id: DialogId,
    input_message_content: td_api::InputMessageContent,
    td: &Td,
) -> Result<InputMessageContent> {
    let content = match input_message_content {
        td_api::InputMessageContent::InputMessageText { .. } => {
            let input_message_text =
                process_input_message_text(td, dialog_id, input_message_content, false)?;

            // No text reaches a length past i64::MAX, where upstream's cast
            // wraps.
            if i64::try_from(utf8_length(&input_message_text.text.text)).unwrap_or(i64::MAX)
                > td.option_manager
                    .get_option_integer("message_text_length_max", 0)
            {
                return Err(Status::error(400, "Message is too long"));
            }

            // A user account looks up the link preview here, which a bot never
            // does.
            MessageContent::MessageText(MessageText {
                text: input_message_text.text,
            })
        }
    };

    // A text sets no self-destruct type, which every chat takes.
    Ok(InputMessageContent { content })
}

// Ported from td/telegram/MessageContent.cpp, get_input_message_content(), for
// a bot's text.
pub(crate) fn get_input_message_content(
    dialog_id: DialogId,
    input_message_content: Option<td_api::InputMessageContent>,
    td: &Td,
) -> Result<InputMessageContent> {
    let Some(mut input_message_content) = input_message_content else {
        return Err(Status::error(
            400,
            "Input message content must be non-empty",
        ));
    };

    // Upstream takes the file of a content that has one here, which a text
    // has not.
    let caption = get_formatted_text(
        td,
        dialog_id,
        extract_input_caption(&mut input_message_content),
        true,
        false,
        None,
    )?;
    // No caption reaches a length past i64::MAX, where upstream's cast wraps.
    if i64::try_from(utf8_length(&caption.text)).unwrap_or(i64::MAX)
        > td.option_manager
            .get_option_integer("message_caption_length_max", 0)
    {
        return Err(Status::error(400, "Message caption is too long"));
    }
    create_input_message_content(dialog_id, input_message_content, td)
}

// Ported from td/telegram/MessageContent.cpp, get_message_content_object(), a
// server message's text, without its link preview.
pub(crate) fn get_message_content_object(
    content: &MessageContent,
    td: &Td,
    skip_bot_commands: bool,
    max_media_timestamp: i32,
) -> td_api::MessageContent {
    // Upstream asserts CHECK(content != nullptr) here.
    match content {
        MessageContent::MessageText(m) => {
            // A text that can be an animated emoji stays a text, since a bot
            // gets no animated emoji (td/telegram/StickersManager.cpp,
            // StickersManager::get_animated_emoji_object(const string &emoji,
            //     CustomEmojiId custom_emoji_id)).
            td_api::MessageContent::MessageText {
                text: Some(get_formatted_text_object(
                    Some(&td.user_manager),
                    &m.text,
                    skip_bot_commands,
                    max_media_timestamp,
                )),
            }
        }
    }
}

// Ported from td/telegram/MessageContent.cpp, get_message_content_text(), for
// a text.
pub(crate) fn get_message_content_text(content: &MessageContent) -> &FormattedText {
    // Upstream asserts CHECK(content != nullptr) here.
    match content {
        MessageContent::MessageText(m) => &m.text,
    }
}
