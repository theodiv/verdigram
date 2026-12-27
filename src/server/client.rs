// Ported from telegram-bot-api/Client.cpp of telegram-bot-api at the commit in
// crate::pins::BOT_API_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::server::query::{JsonQueryError, Query, fail_query};
use crate::tdlib::synchronous_requests::do_request;
use crate::tdlib::td_api::{
    self, DateTimeFormattingType, DateTimePartPrecision, TextEntityType, TextParseMode,
};
use crate::tdutils::json_builder::{JsonObject, JsonValue, JsonValueType, json_decode};
use crate::tdutils::status::{Result, Status};
use crate::tdutils::strings::{begins_with, is_digit, to_lower, to_lower_inplace};

// Ported from telegram-bot-api/Client.cpp,
// Client::fail_query_with_error(PromisedQueryPtr query, int32 error_code,
//     td::CSlice error_message, td::CSlice default_message), without its query,
// its rate limit, and its rewrites of Telegram's error names.
pub(crate) fn fail_query_with_error<'a>(
    mut error_code: i32,
    mut error_message: &'a [u8],
    default_message: &'a [u8],
) -> JsonQueryError {
    if error_code < 400 || error_code == 404 {
        error_code = 400;
    } else if error_code == 403 {
        let mut is_server_error = true;
        for &c in error_message {
            if c == b'_' || c.is_ascii_uppercase() || is_digit(c) {
                continue;
            }

            is_server_error = false;
            break;
        }
        if is_server_error {
            error_code = 400;
        }
    }
    if error_code == 400 && !default_message.is_empty() {
        error_message = default_message;
    }
    let prefix: &[u8] = match error_code {
        400 => b"Bad Request",
        401 => b"Unauthorized",
        403 => b"Forbidden",
        500 => b"Internal Server Error",
        _ => {
            let mut description = b"Bad Request: ".to_vec();
            description.extend_from_slice(error_message);
            return fail_query(400, &description);
        }
    };

    if begins_with(error_message, prefix) {
        fail_query(error_code, error_message)
    } else {
        let mut error_str = prefix.to_vec();
        if let Some((&first, rest)) = error_message.split_first() {
            error_str.extend_from_slice(b": ");
            if rest
                .first()
                .is_some_and(|&c| c == b'_' || c.is_ascii_uppercase())
            {
                error_str.extend_from_slice(error_message);
            } else {
                error_str.push(to_lower(first));
                error_str.extend_from_slice(rest);
            }
        }
        fail_query(error_code, &error_str)
    }
}

// Ported from telegram-bot-api/Client.cpp, Client::JsonEntity, as the fields
// its store() writes, without its client.
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct JsonEntity {
    pub(crate) offset: i32,
    pub(crate) length: i32,
    pub(crate) r#type: &'static [u8],
    pub(crate) language: Option<Vec<u8>>,
    pub(crate) url: Option<Vec<u8>>,
    pub(crate) user: Option<i64>,
    pub(crate) custom_emoji_id: Option<Vec<u8>>,
    pub(crate) unix_time: Option<i32>,
    pub(crate) date_time_format: Option<Vec<u8>>,
}

impl JsonEntity {
    // Ported from telegram-bot-api/Client.cpp, Client::JsonEntity::store(),
    // with a text mention's user as its ID alone.
    fn store(entity: &td_api::TextEntity) -> Option<Self> {
        let mut object = Self {
            offset: entity.offset,
            length: entity.length,
            ..Self::default()
        };
        match &entity.r#type {
            Some(TextEntityType::TextEntityTypeMention) => object.r#type = b"mention",
            Some(TextEntityType::TextEntityTypeHashtag) => object.r#type = b"hashtag",
            Some(TextEntityType::TextEntityTypeCashtag) => object.r#type = b"cashtag",
            Some(TextEntityType::TextEntityTypeBotCommand) => object.r#type = b"bot_command",
            Some(TextEntityType::TextEntityTypeUrl) => object.r#type = b"url",
            Some(TextEntityType::TextEntityTypeEmailAddress) => object.r#type = b"email",
            Some(TextEntityType::TextEntityTypePhoneNumber) => object.r#type = b"phone_number",
            Some(TextEntityType::TextEntityTypeBankCardNumber) => {
                object.r#type = b"bank_card_number";
            }
            Some(TextEntityType::TextEntityTypeTonAddress) => object.r#type = b"ton_address",
            Some(TextEntityType::TextEntityTypeBold) => object.r#type = b"bold",
            Some(TextEntityType::TextEntityTypeItalic) => object.r#type = b"italic",
            Some(TextEntityType::TextEntityTypeUnderline) => object.r#type = b"underline",
            Some(TextEntityType::TextEntityTypeStrikethrough) => object.r#type = b"strikethrough",
            Some(TextEntityType::TextEntityTypeSpoiler) => object.r#type = b"spoiler",
            Some(TextEntityType::TextEntityTypeCode) => object.r#type = b"code",
            Some(TextEntityType::TextEntityTypePre) => object.r#type = b"pre",
            Some(TextEntityType::TextEntityTypePreCode { language }) => {
                object.r#type = b"pre";
                object.language = Some(language.clone());
            }
            Some(TextEntityType::TextEntityTypeTextUrl { url }) => {
                object.r#type = b"text_link";
                object.url = Some(url.clone());
            }
            Some(TextEntityType::TextEntityTypeMentionName { user_id }) => {
                object.r#type = b"text_mention";
                object.user = Some(*user_id);
            }
            Some(TextEntityType::TextEntityTypeCustomEmoji { custom_emoji_id }) => {
                object.r#type = b"custom_emoji";
                object.custom_emoji_id = Some(custom_emoji_id.to_string().into_bytes());
            }
            Some(TextEntityType::TextEntityTypeBlockQuote) => object.r#type = b"blockquote",
            Some(TextEntityType::TextEntityTypeExpandableBlockQuote) => {
                object.r#type = b"expandable_blockquote";
            }
            Some(TextEntityType::TextEntityTypeDateTime {
                unix_time,
                formatting_type,
            }) => {
                object.r#type = b"date_time";
                object.unix_time = Some(*unix_time);
                object.date_time_format = Some(get_date_time_format(formatting_type.as_ref()));
            }
            // The caller skips a media timestamp, and TDLib gives each entity
            // a type, which upstream reads unchecked.
            Some(TextEntityType::TextEntityTypeMediaTimestamp { .. }) | None => return None,
        }
        Some(object)
    }
}

// Ported from telegram-bot-api/Client.cpp, Client::JsonVectorEntities,
// without its client.
struct JsonVectorEntities<'a> {
    entities: &'a [Option<td_api::TextEntity>],
}

impl JsonVectorEntities<'_> {
    // Ported from telegram-bot-api/Client.cpp,
    // Client::JsonVectorEntities::store().
    fn store(&self) -> Vec<JsonEntity> {
        let mut array = Vec::new();
        for entity in self.entities {
            // TDLib gives each entity, which upstream reads unchecked.
            let Some(entity) = entity else {
                continue;
            };
            let entity_type = &entity.r#type;
            if !matches!(
                entity_type,
                Some(TextEntityType::TextEntityTypeMediaTimestamp { .. })
            ) {
                array.extend(JsonEntity::store(entity));
            }
        }
        array
    }
}

// Ported from telegram-bot-api/Client.cpp, Client::JsonMessage, with its
// message's content alone.
pub(crate) struct JsonMessage<'a> {
    pub(crate) message: &'a td_api::Message,
}

impl<'a> JsonMessage<'a> {
    // Ported from telegram-bot-api/Client.cpp,
    // Client::JsonMessage::add_caption(), without show_caption_above_media.
    fn add_caption(caption: &'a td_api::FormattedText) -> (&'a [u8], Option<Vec<JsonEntity>>) {
        if !caption.text.is_empty() {
            let mut entities = None;
            if !caption.entities.is_empty() {
                entities = Some(
                    JsonVectorEntities {
                        entities: &caption.entities,
                    }
                    .store(),
                );
            }
            return (&caption.text, entities);
        }
        (&[], None)
    }

    // Ported from telegram-bot-api/Client.cpp, Client::JsonMessage::store(),
    // the text and the entities of a text message, or the caption and its
    // entities of each captioned media.
    pub(crate) fn store(&self) -> (&'a [u8], Option<Vec<JsonEntity>>) {
        match &self.message.content {
            Some(td_api::MessageContent::MessageText { text: Some(text) }) => {
                let mut entities = None;
                if !text.entities.is_empty() {
                    entities = Some(
                        JsonVectorEntities {
                            entities: &text.entities,
                        }
                        .store(),
                    );
                }
                (&text.text, entities)
            }
            Some(td_api::MessageContent::MessageAnimation {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            Some(td_api::MessageContent::MessageAudio {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            Some(td_api::MessageContent::MessageDocument {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            Some(td_api::MessageContent::MessagePaidMedia {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            Some(td_api::MessageContent::MessagePhoto {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            Some(td_api::MessageContent::MessageVideo {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            Some(td_api::MessageContent::MessageVoiceNote {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            Some(td_api::MessageContent::MessageWidget {
                caption: Some(caption),
            }) => Self::add_caption(caption),
            // TDLib fills both in each message it sends, and upstream reads
            // them unchecked.
            None | Some(td_api::MessageContent::MessageText { text: None }) => (&[], None),
            Some(
                td_api::MessageContent::MessageAnimation { caption: None }
                | td_api::MessageContent::MessageAudio { caption: None }
                | td_api::MessageContent::MessageDocument { caption: None }
                | td_api::MessageContent::MessagePaidMedia { caption: None }
                | td_api::MessageContent::MessagePhoto { caption: None }
                | td_api::MessageContent::MessageVideo { caption: None }
                | td_api::MessageContent::MessageVoiceNote { caption: None }
                | td_api::MessageContent::MessageWidget { caption: None },
            ) => (&[], None),
        }
    }
}

// Ported from telegram-bot-api/Client.cpp, Client::get_input_entities().
fn get_input_entities(query: &Query<'_>, field_name: &[u8]) -> JsonValue {
    let entities = query.arg(field_name);
    if !entities.is_empty() {
        let r_value = json_decode(entities);
        if let Ok(value) = r_value {
            return value;
        }
    }

    JsonValue::Null
}

// Ported from telegram-bot-api/Client.cpp, Client::get_caption().
#[cfg_attr(not(test), expect(dead_code, reason = "no check reads a caption yet"))]
fn get_caption(query: &Query<'_>, recorder: &mut Recorder) -> Result<td_api::FormattedText> {
    get_formatted_text(
        query.arg(b"caption").to_vec(),
        query.arg(b"parse_mode").to_vec(),
        get_input_entities(query, b"caption_entities"),
        recorder,
    )
}

// Ported from telegram-bot-api/Client.cpp, Client::get_text_entity_type().
fn get_text_entity_type(object: &mut JsonObject) -> Result<Option<TextEntityType>> {
    let r#type = object.get_required_string_field(b"type")?;
    if r#type.is_empty() {
        return Err(Status::error(0, "Type is not specified"));
    }

    if r#type == b"bold" {
        return Ok(Some(TextEntityType::TextEntityTypeBold));
    }
    if r#type == b"italic" {
        return Ok(Some(TextEntityType::TextEntityTypeItalic));
    }
    if r#type == b"underline" {
        return Ok(Some(TextEntityType::TextEntityTypeUnderline));
    }
    if r#type == b"strikethrough" {
        return Ok(Some(TextEntityType::TextEntityTypeStrikethrough));
    }
    if r#type == b"spoiler" {
        return Ok(Some(TextEntityType::TextEntityTypeSpoiler));
    }
    if r#type == b"code" {
        return Ok(Some(TextEntityType::TextEntityTypeCode));
    }
    if r#type == b"pre" {
        let language = object.get_optional_string_field(b"language", Vec::new())?;
        if language.is_empty() {
            return Ok(Some(TextEntityType::TextEntityTypePre));
        }
        return Ok(Some(TextEntityType::TextEntityTypePreCode { language }));
    }
    if r#type == b"text_link" {
        let url = object.get_required_string_field(b"url")?;
        return Ok(Some(TextEntityType::TextEntityTypeTextUrl { url }));
    }
    if r#type == b"text_mention" {
        let user = object.extract_required_field(b"user", JsonValueType::Object)?;
        let JsonValue::Object(user_object) = &user else {
            // extract_required_field() returns only a value of the type it is
            // asked for, so no input reaches this.
            return Err(Status::error(400, "Field \"user\" must be of type Object"));
        };
        let user_id = user_object.get_required_long_field(b"id")?;
        return Ok(Some(TextEntityType::TextEntityTypeMentionName { user_id }));
    }
    if r#type == b"custom_emoji" {
        let custom_emoji_id = object.get_required_long_field(b"custom_emoji_id")?;
        return Ok(Some(TextEntityType::TextEntityTypeCustomEmoji {
            custom_emoji_id,
        }));
    }
    if r#type == b"blockquote" {
        return Ok(Some(TextEntityType::TextEntityTypeBlockQuote));
    }
    if r#type == b"expandable_blockquote" {
        return Ok(Some(TextEntityType::TextEntityTypeExpandableBlockQuote));
    }
    if r#type == b"date_time" {
        let unix_time = object.get_required_int_field(b"unix_time")?;
        let format = object.get_optional_string_field(b"date_time_format", Vec::new())?;
        let formatting_type = get_date_time_formatting_type(&format)?;
        return Ok(Some(TextEntityType::TextEntityTypeDateTime {
            unix_time,
            formatting_type,
        }));
    }
    if r#type == b"mention"
        || r#type == b"hashtag"
        || r#type == b"cashtag"
        || r#type == b"bot_command"
        || r#type == b"url"
        || r#type == b"email"
        || r#type == b"phone_number"
        || r#type == b"bank_card_number"
        || r#type == b"ton_address"
    {
        return Ok(None);
    }

    Err(Status::error(0, "Unsupported type specified"))
}

// Ported from telegram-bot-api/Client.cpp, Client::get_text_entity().
fn get_text_entity(value: JsonValue) -> Result<Option<td_api::TextEntity>> {
    let JsonValue::Object(mut object) = value else {
        return Err(Status::error(400, "expected an Object"));
    };

    let offset = object.get_required_int_field(b"offset")?;
    let length = object.get_required_int_field(b"length")?;
    let r#type = get_text_entity_type(&mut object)?;

    if r#type.is_none() {
        return Ok(None);
    }

    Ok(Some(td_api::TextEntity {
        offset,
        length,
        r#type,
    }))
}

// Ported from telegram-bot-api/Client.cpp, Client::get_formatted_text().
fn get_formatted_text(
    text: Vec<u8>,
    mut parse_mode: Vec<u8>,
    input_entities: JsonValue,
    recorder: &mut Recorder,
) -> Result<td_api::FormattedText> {
    if text.len() > 1 << 15 {
        return Err(Status::error(400, "Text is too long"));
    }

    to_lower_inplace(&mut parse_mode);
    if !text.is_empty() && !parse_mode.is_empty() && parse_mode != b"none" {
        let text_parse_mode = if parse_mode == b"markdown" {
            TextParseMode::TextParseModeMarkdown { version: 1 }
        } else if parse_mode == b"markdownv2" {
            TextParseMode::TextParseModeMarkdown { version: 2 }
        } else if parse_mode == b"html" {
            TextParseMode::TextParseModeHtml
        } else {
            return Err(Status::error(400, "Unsupported parse_mode"));
        };

        // The server's execute() reaches the request through TDLib's static
        // request, which passes it and its answer on unchanged
        // (telegram-bot-api/Client.cpp, Client::execute();
        // td/telegram/ClientActor.cpp, ClientActor::execute();
        // td/telegram/Td.cpp, Td::static_request();
        // td/telegram/SynchronousRequests.cpp,
        // SynchronousRequests::run_request()).
        let parsed_text = do_request(
            td_api::ParseTextEntities {
                text,
                parse_mode: Some(text_parse_mode),
            },
            recorder,
        );
        return match parsed_text {
            Err(error) => Err(Status::error(error.code, error.message)),
            Ok(formatted_text) => Ok(formatted_text),
        };
    }

    let mut entities = Vec::new();
    if let JsonValue::Array(input_entities) = input_entities {
        for input_entity in input_entities {
            let r_entity = get_text_entity(input_entity);
            let entity = match r_entity {
                Ok(entity) => entity,
                Err(error) => {
                    return Err(Status::error(
                        400,
                        [b"Can't parse MessageEntity: ".as_slice(), error.message()].concat(),
                    ));
                }
            };
            if entity.is_none() {
                continue;
            }
            entities.push(entity);
        }
    }

    Ok(td_api::FormattedText { text, entities })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::get_input_message_text(const Query *query), without its link preview
// options.
fn get_input_message_text(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    get_input_message_text_from_text(
        query.arg(b"text").to_vec(),
        query.arg(b"parse_mode").to_vec(),
        get_input_entities(query, b"entities"),
        recorder,
    )
}

// Ported from telegram-bot-api/Client.cpp,
// Client::get_input_message_text(td::string text), without its link preview
// options.
fn get_input_message_text_from_text(
    text: Vec<u8>,
    parse_mode: Vec<u8>,
    input_entities: JsonValue,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    if text.is_empty() {
        return Err(Status::error(400, "Message text is empty"));
    }

    let formatted_text = get_formatted_text(text, parse_mode, input_entities, recorder)?;

    Ok(td_api::InputMessageContent::InputMessageText {
        text: Some(formatted_text),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_send_message_query(), without its flood limit, up to its
// field.
pub(crate) fn process_send_message_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    get_input_message_text(query, recorder)
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_send_animation_query(), its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_animation_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessageAnimation {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp, Client::process_send_audio_query(),
// its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_audio_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessageAudio {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_send_document_query(), its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_document_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessageDocument {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp, Client::process_send_photo_query(),
// its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_photo_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessagePhoto {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_send_live_photo_query(), its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_live_photo_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessagePhoto {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp, Client::process_send_video_query(),
// its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_video_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessageVideo {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp, Client::process_send_voice_query(),
// its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_voice_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessageVoiceNote {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_send_paid_media_query(), its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_paid_media_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessagePaidMedia {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp, Client::process_send_widget_query(),
// its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_widget_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessageWidget {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_send_shared_widget_query(), its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
pub(crate) fn process_send_shared_widget_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    let caption = get_caption(query, recorder)?;
    Ok(td_api::InputMessageContent::InputMessageSharedWidget {
        caption: Some(caption),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_copy_message_query(), its copy options.
#[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
pub(crate) fn process_copy_message_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::MessageCopyOptions> {
    let replace_caption = query.has_arg(b"caption");
    let mut caption = None;
    if replace_caption {
        caption = Some(get_caption(query, recorder)?);
    }
    Ok(td_api::MessageCopyOptions {
        send_copy: true,
        replace_caption,
        new_caption: caption,
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_edit_message_text_query(), its text.
#[cfg_attr(not(test), expect(dead_code, reason = "no check edits a message yet"))]
pub(crate) fn process_edit_message_text_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    get_input_message_text(query, recorder)
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_edit_message_caption_query(), its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check edits a message yet"))]
pub(crate) fn process_edit_message_caption_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::FormattedText> {
    get_caption(query, recorder)
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_edit_ephemeral_message_text_query(), its text.
#[cfg_attr(not(test), expect(dead_code, reason = "no check edits a message yet"))]
pub(crate) fn process_edit_ephemeral_message_text_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::InputMessageContent> {
    get_input_message_text(query, recorder)
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_edit_ephemeral_message_caption_query(), its caption.
#[cfg_attr(not(test), expect(dead_code, reason = "no check edits a message yet"))]
pub(crate) fn process_edit_ephemeral_message_caption_query(
    query: &Query<'_>,
    recorder: &mut Recorder,
) -> Result<td_api::FormattedText> {
    get_caption(query, recorder)
}

// Ported from telegram-bot-api/Client.cpp, Client::get_date_time_format().
fn get_date_time_format(formatting_type: Option<&DateTimeFormattingType>) -> Vec<u8> {
    let Some(formatting_type) = formatting_type else {
        return Vec::new();
    };
    match formatting_type {
        DateTimeFormattingType::DateTimeFormattingTypeRelative => b"r".to_vec(),
        DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
            time_precision,
            date_precision,
            show_day_of_week,
        } => {
            let mut format = Vec::new();
            if *show_day_of_week {
                format.push(b'w');
            }
            // TDLib gives both precisions, which upstream reads unchecked.
            match date_precision {
                Some(DateTimePartPrecision::DateTimePartPrecisionNone) | None => {}
                Some(DateTimePartPrecision::DateTimePartPrecisionShort) => format.push(b'd'),
                Some(DateTimePartPrecision::DateTimePartPrecisionLong) => format.push(b'D'),
            }
            match time_precision {
                Some(DateTimePartPrecision::DateTimePartPrecisionNone) | None => {}
                Some(DateTimePartPrecision::DateTimePartPrecisionShort) => format.push(b't'),
                Some(DateTimePartPrecision::DateTimePartPrecisionLong) => format.push(b'T'),
            }
            format
        }
    }
}

// Ported from telegram-bot-api/Client.cpp,
// Client::get_date_time_formatting_type().
fn get_date_time_formatting_type(format: &[u8]) -> Result<Option<DateTimeFormattingType>> {
    if format.is_empty() {
        return Ok(None);
    }
    if format == b"r" || format == b"R" {
        return Ok(Some(DateTimeFormattingType::DateTimeFormattingTypeRelative));
    }
    let mut time_precision = None;
    let mut date_precision = None;
    let mut show_day_of_week = false;
    for &c in format {
        match c {
            b't' => {
                time_precision = Some(DateTimePartPrecision::DateTimePartPrecisionShort);
            }
            b'T' => {
                time_precision = Some(DateTimePartPrecision::DateTimePartPrecisionLong);
            }
            b'd' => {
                date_precision = Some(DateTimePartPrecision::DateTimePartPrecisionShort);
            }
            b'D' => {
                date_precision = Some(DateTimePartPrecision::DateTimePartPrecisionLong);
            }
            b'w' | b'W' => {
                show_day_of_week = true;
            }
            _ => return Err(Status::error(400, "Invalid date-time format specified")),
        }
    }
    Ok(Some(
        DateTimeFormattingType::DateTimeFormattingTypeAbsolute {
            time_precision,
            date_precision,
            show_day_of_week,
        },
    ))
}

#[cfg(test)]
mod tests;
