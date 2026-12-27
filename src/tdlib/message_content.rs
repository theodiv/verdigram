// Ported from td/telegram/MessageContent.h and td/telegram/MessageContent.cpp
// of TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::document::{self, Document};
use crate::tdlib::documents_manager::RemoteDocument;
use crate::tdlib::input_message_text::process_input_message_text;
use crate::tdlib::message_content_dup_type::MessageContentDupType;
use crate::tdlib::message_copy_options::MessageCopyOptions;
use crate::tdlib::message_entity::{FormattedText, get_formatted_text, get_formatted_text_object};
use crate::tdlib::td::Td;
use crate::tdlib::td_api;
use crate::tdlib::telegram_api;
use crate::tdutils::status::{Result, Status};
use crate::tdutils::utf8::utf8_length;

// Ported from td/telegram/MessageContent.h, MessageContent, with a text and
// each captioned media.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its upstream class"
)]
#[derive(Debug)]
pub(crate) enum MessageContent {
    MessageText(MessageText),
    MessageAnimation(MessageAnimation),
    MessageAudio(MessageAudio),
    MessageDocument(MessageDocument),
    MessagePhoto(MessagePhoto),
    MessageVideo(MessageVideo),
    MessageVoiceNote(MessageVoiceNote),
    MessagePaidMedia(MessagePaidMedia),
    MessageWidget(MessageWidget),
}

// Ported from td/telegram/MessageContent.h, InputMessageContent, with the
// content alone.
#[derive(Debug)]
pub(crate) struct InputMessageContent {
    pub(crate) content: MessageContent,
}

// Ported from td/telegram/MessageContent.cpp, MessageText, with the text alone.
#[derive(Clone, Debug)]
pub(crate) struct MessageText {
    pub(crate) text: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessageAnimation, with the
// caption alone.
#[derive(Clone, Debug)]
pub(crate) struct MessageAnimation {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessageAudio, with the caption
// alone.
#[derive(Clone, Debug)]
pub(crate) struct MessageAudio {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessageDocument, with the
// caption alone.
#[derive(Clone, Debug)]
pub(crate) struct MessageDocument {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessagePhoto, with the caption
// alone.
#[derive(Clone, Debug)]
pub(crate) struct MessagePhoto {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessageVideo, with the caption
// alone.
#[derive(Clone, Debug)]
pub(crate) struct MessageVideo {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessageVoiceNote, with the
// caption alone.
#[derive(Clone, Debug)]
pub(crate) struct MessageVoiceNote {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessagePaidMedia, with the
// caption alone.
#[derive(Clone, Debug)]
pub(crate) struct MessagePaidMedia {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, MessageWidget, with the caption
// alone.
#[derive(Clone, Debug)]
pub(crate) struct MessageWidget {
    caption: FormattedText,
}

// Ported from td/telegram/MessageContent.cpp, extract_input_caption(), without
// a poll's description.
fn extract_input_caption(
    input_message_content: &mut td_api::InputMessageContent,
) -> Option<td_api::FormattedText> {
    match input_message_content {
        td_api::InputMessageContent::InputMessageAnimation { caption } => caption.take(),
        td_api::InputMessageContent::InputMessageAudio { caption } => caption.take(),
        td_api::InputMessageContent::InputMessageDocument { caption } => caption.take(),
        td_api::InputMessageContent::InputMessagePaidMedia { caption } => caption.take(),
        td_api::InputMessageContent::InputMessagePhoto { caption } => caption.take(),
        td_api::InputMessageContent::InputMessageVideo { caption } => caption.take(),
        td_api::InputMessageContent::InputMessageVoiceNote { caption } => caption.take(),
        td_api::InputMessageContent::InputMessageWidget { caption } => caption.take(),
        td_api::InputMessageContent::InputMessageSharedWidget { caption } => caption.take(),
        td_api::InputMessageContent::InputMessageText { .. } => None,
    }
}

// Ported from td/telegram/MessageContent.cpp, create_input_message_content(),
// for a bot's text and each captioned media, without a media's file and its
// other arguments.
fn create_input_message_content(
    dialog_id: DialogId,
    input_message_content: td_api::InputMessageContent,
    td: &Td,
    caption: FormattedText,
    recorder: &mut Recorder,
) -> Result<InputMessageContent> {
    let content = match input_message_content {
        td_api::InputMessageContent::InputMessageText { .. } => {
            let input_message_text =
                process_input_message_text(td, dialog_id, input_message_content, false, recorder)?;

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
        td_api::InputMessageContent::InputMessageAnimation { .. } => {
            MessageContent::MessageAnimation(MessageAnimation { caption })
        }
        td_api::InputMessageContent::InputMessageAudio { .. } => {
            MessageContent::MessageAudio(MessageAudio { caption })
        }
        td_api::InputMessageContent::InputMessageDocument { .. } => {
            MessageContent::MessageDocument(MessageDocument { caption })
        }
        td_api::InputMessageContent::InputMessagePaidMedia { .. } => {
            MessageContent::MessagePaidMedia(MessagePaidMedia { caption })
        }
        td_api::InputMessageContent::InputMessagePhoto { .. } => {
            MessageContent::MessagePhoto(MessagePhoto { caption })
        }
        td_api::InputMessageContent::InputMessageVideo { .. } => {
            MessageContent::MessageVideo(MessageVideo { caption })
        }
        td_api::InputMessageContent::InputMessageVoiceNote { .. } => {
            MessageContent::MessageVoiceNote(MessageVoiceNote { caption })
        }
        td_api::InputMessageContent::InputMessageWidget { .. } => {
            MessageContent::MessageWidget(MessageWidget { caption })
        }
        td_api::InputMessageContent::InputMessageSharedWidget { .. } => {
            MessageContent::MessageWidget(MessageWidget { caption })
        }
    };

    // The server sets no self-destruct type, which every chat takes.
    Ok(InputMessageContent { content })
}

// Ported from td/telegram/MessageContent.cpp, get_input_message_content(), for
// a bot's text and each captioned media.
pub(crate) fn get_input_message_content(
    dialog_id: DialogId,
    input_message_content: Option<td_api::InputMessageContent>,
    td: &Td,
    recorder: &mut Recorder,
) -> Result<InputMessageContent> {
    let Some(mut input_message_content) = input_message_content else {
        return Err(Status::error(
            400,
            "Input message content must be non-empty",
        ));
    };

    // Upstream takes the file of a content that has one here, and
    // create_input_message_content() checks it and a media's other arguments,
    // all of which a check takes as valid.
    let caption = get_formatted_text(
        td,
        dialog_id,
        extract_input_caption(&mut input_message_content),
        true,
        false,
        None,
        recorder,
    )?;
    // No caption reaches a length past i64::MAX, where upstream's cast wraps.
    if i64::try_from(utf8_length(&caption.text)).unwrap_or(i64::MAX)
        > td.option_manager
            .get_option_integer("message_caption_length_max", 0)
    {
        return Err(Status::error(400, "Message caption is too long"));
    }
    create_input_message_content(dialog_id, input_message_content, td, caption, recorder)
}

// Ported from td/telegram/MessageContent.cpp,
// get_document_message_content(Document &&parsed_document, ...), without the
// other arguments.
fn get_document_message_content(
    parsed_document: Document,
    caption: FormattedText,
) -> MessageContent {
    match parsed_document.r#type {
        document::Type::Animation => MessageContent::MessageAnimation(MessageAnimation { caption }),
        document::Type::Audio => MessageContent::MessageAudio(MessageAudio { caption }),
        document::Type::General => MessageContent::MessageDocument(MessageDocument { caption }),
        document::Type::Video => MessageContent::MessageVideo(MessageVideo { caption }),
        document::Type::VoiceNote => MessageContent::MessageVoiceNote(MessageVoiceNote { caption }),
    }
}

// Ported from td/telegram/MessageContent.cpp,
// get_document_message_content(Td *td, ...), without the other arguments.
fn get_document_message_content_from_server(
    td: &Td,
    document: telegram_api::Document,
    caption: FormattedText,
) -> MessageContent {
    get_document_message_content(
        td.documents_manager
            .on_get_document(RemoteDocument::from(document)),
        caption,
    )
}

// Ported from td/telegram/MessageContent.cpp, get_message_content(), a text
// without a rich message, or each captioned media.
pub(crate) fn get_message_content(
    td: &Td,
    message: FormattedText,
    media_ptr: Option<telegram_api::MessageMedia>,
) -> MessageContent {
    // TDLib is authorized before the server runs a request
    // (telegram-bot-api/Client.cpp, Client::loop()), so it keeps the media,
    // whose file and other fields a check takes as those of the media sent.
    match media_ptr {
        None => MessageContent::MessageText(MessageText { text: message }),
        Some(telegram_api::MessageMedia::MessageMediaPhoto) => {
            MessageContent::MessagePhoto(MessagePhoto { caption: message })
        }
        Some(telegram_api::MessageMedia::MessageMediaDocument { document }) => {
            get_document_message_content_from_server(td, document, message)
        }
        Some(telegram_api::MessageMedia::MessageMediaPaidMedia) => {
            MessageContent::MessagePaidMedia(MessagePaidMedia { caption: message })
        }
        Some(telegram_api::MessageMedia::MessageMediaWidget) => {
            MessageContent::MessageWidget(MessageWidget { caption: message })
        }
    }
}

// Ported from td/telegram/MessageContent.cpp, dup_message_content().
#[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
pub(crate) fn dup_message_content(
    content: &MessageContent,
    r#type: MessageContentDupType,
    copy_options: MessageCopyOptions,
) -> Option<MessageContent> {
    let is_copy = matches!(
        r#type,
        MessageContentDupType::Copy | MessageContentDupType::ServerCopy
    );
    let replace_caption = is_copy && copy_options.replace_caption;
    match content {
        MessageContent::MessageAnimation(m) => {
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessageAnimation(result))
        }
        MessageContent::MessageAudio(m) => {
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessageAudio(result))
        }
        MessageContent::MessageDocument(m) => {
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessageDocument(result))
        }
        MessageContent::MessagePaidMedia(m) => {
            if is_copy {
                return None;
            }
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessagePaidMedia(result))
        }
        MessageContent::MessagePhoto(m) => {
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessagePhoto(result))
        }
        MessageContent::MessageText(m) => {
            // A copy keeps a bot's entities (td/telegram/MessageEntity.cpp,
            // remove_unallowed_entities()).
            Some(MessageContent::MessageText(m.clone()))
        }
        MessageContent::MessageVideo(m) => {
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessageVideo(result))
        }
        MessageContent::MessageVoiceNote(m) => {
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessageVoiceNote(result))
        }
        MessageContent::MessageWidget(m) => {
            if is_copy {
                return None;
            }
            let mut result = m.clone();
            if replace_caption {
                result.caption = copy_options.new_caption;
            }
            Some(MessageContent::MessageWidget(result))
        }
    }
}

// Ported from td/telegram/MessageContent.cpp, get_message_content_object(), a
// server message's text, without its link preview, or caption.
pub(crate) fn get_message_content_object(
    content: &MessageContent,
    td: &Td,
    skip_bot_commands: bool,
    max_media_timestamp: i32,
) -> td_api::MessageContent {
    let get_text_object = |text: &FormattedText| {
        get_formatted_text_object(
            Some(&td.user_manager),
            text,
            skip_bot_commands,
            max_media_timestamp,
        )
    };
    match content {
        MessageContent::MessageAnimation(m) => td_api::MessageContent::MessageAnimation {
            caption: Some(get_text_object(&m.caption)),
        },
        MessageContent::MessageAudio(m) => td_api::MessageContent::MessageAudio {
            caption: Some(get_text_object(&m.caption)),
        },
        MessageContent::MessageDocument(m) => td_api::MessageContent::MessageDocument {
            caption: Some(get_text_object(&m.caption)),
        },
        MessageContent::MessagePhoto(m) => td_api::MessageContent::MessagePhoto {
            caption: Some(get_text_object(&m.caption)),
        },
        MessageContent::MessageText(m) => {
            // A text that can be an animated emoji stays a text, since a bot
            // gets no animated emoji (td/telegram/StickersManager.cpp,
            // StickersManager::get_animated_emoji_object(const string &emoji,
            //     CustomEmojiId custom_emoji_id)).
            td_api::MessageContent::MessageText {
                text: Some(get_text_object(&m.text)),
            }
        }
        MessageContent::MessageVideo(m) => td_api::MessageContent::MessageVideo {
            caption: Some(get_text_object(&m.caption)),
        },
        MessageContent::MessageVoiceNote(m) => td_api::MessageContent::MessageVoiceNote {
            caption: Some(get_text_object(&m.caption)),
        },
        MessageContent::MessagePaidMedia(m) => td_api::MessageContent::MessagePaidMedia {
            caption: Some(get_text_object(&m.caption)),
        },
        MessageContent::MessageWidget(m) => td_api::MessageContent::MessageWidget {
            caption: Some(get_text_object(&m.caption)),
        },
    }
}

// Ported from td/telegram/MessageContent.cpp, get_message_content_text(),
// without a game, a gift, or a poll.
pub(crate) fn get_message_content_text(content: &MessageContent) -> Option<&FormattedText> {
    match content {
        MessageContent::MessageText(m) => Some(&m.text),
        MessageContent::MessageAnimation(_)
        | MessageContent::MessageAudio(_)
        | MessageContent::MessageDocument(_)
        | MessageContent::MessagePhoto(_)
        | MessageContent::MessageVideo(_)
        | MessageContent::MessageVoiceNote(_)
        | MessageContent::MessagePaidMedia(_)
        | MessageContent::MessageWidget(_) => get_message_content_caption(content),
    }
}

// Ported from td/telegram/MessageContent.cpp, get_message_content_caption(),
// without an invoice.
fn get_message_content_caption(content: &MessageContent) -> Option<&FormattedText> {
    match content {
        MessageContent::MessageAnimation(m) => Some(&m.caption),
        MessageContent::MessageAudio(m) => Some(&m.caption),
        MessageContent::MessageDocument(m) => Some(&m.caption),
        MessageContent::MessagePaidMedia(m) => Some(&m.caption),
        MessageContent::MessagePhoto(m) => Some(&m.caption),
        MessageContent::MessageVideo(m) => Some(&m.caption),
        MessageContent::MessageVoiceNote(m) => Some(&m.caption),
        MessageContent::MessageWidget(m) => Some(&m.caption),
        MessageContent::MessageText(_) => None,
    }
}

#[cfg(test)]
mod tests;
