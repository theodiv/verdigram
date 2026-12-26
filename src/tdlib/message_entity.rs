// Ported from td/telegram/MessageEntity.h and td/telegram/MessageEntity.cpp of
// TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use std::fmt;
use std::mem;

use crate::runtime::{Recorder, c_str_at, sort};
use crate::tdlib::cleaning::{clean_input_string, is_empty_string, replace_offending_characters};
use crate::tdlib::custom_emoji_id::CustomEmojiId;
use crate::tdlib::dialog_id::DialogId;
use crate::tdlib::formatted_date::FormattedDate;
use crate::tdlib::link_manager::{
    check_link, get_checked_link, get_link_custom_emoji_id, get_link_formatted_date,
    get_link_user_id,
};
use crate::tdlib::td::Td;
use crate::tdlib::td_api::{self, TextEntityType};
use crate::tdlib::telegram_api;
use crate::tdlib::user_id::UserId;
use crate::tdlib::user_manager::UserManager;
use crate::tdutils::algorithm::{combine, remove_if};
use crate::tdutils::status::{Result, Status};
use crate::tdutils::strings::{
    begins_with, hex_to_int, is_alnum, is_alpha, is_digit, is_hex_digit, is_space, to_integer,
    to_integer_safe, to_lower_slice,
};
use crate::tdutils::utf8::{
    append_utf8_character_unsafe, check_utf8, is_utf8_character_first_code_unit, utf8_utf16_length,
};

// Ported from td/telegram/MessageEntity.h, MessageEntity::Type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Type {
    Mention,
    Hashtag,
    BotCommand,
    Url,
    EmailAddress,
    Bold,
    Italic,
    Code,
    Pre,
    PreCode,
    TextUrl,
    MentionName,
    Cashtag,
    PhoneNumber,
    Underline,
    Strikethrough,
    BlockQuote,
    BankCardNumber,
    MediaTimestamp,
    Spoiler,
    CustomEmoji,
    ExpandableBlockQuote,
    FormattedDate,
    TonAddress,
    Size,
}

// Ported from td/telegram/MessageEntity.h, MessageEntity.
#[derive(Clone, Debug)]
pub(crate) struct MessageEntity {
    pub(crate) r#type: Type,
    pub(crate) offset: i32,
    pub(crate) length: i32,
    media_timestamp: i32,
    date: FormattedDate,
    pub(crate) argument: Vec<u8>,
    pub(crate) user_id: UserId,
    custom_emoji_id: CustomEmojiId,
}

impl MessageEntity {
    // Ported from td/telegram/MessageEntity.h,
    // MessageEntity::MessageEntity(Type type, int32 offset, int32 length,
    //     string argument).
    pub(crate) fn new(r#type: Type, offset: i32, length: i32, argument: Vec<u8>) -> Self {
        Self {
            r#type,
            offset,
            length,
            media_timestamp: -1,
            date: FormattedDate::default(),
            argument,
            user_id: UserId::default(),
            custom_emoji_id: CustomEmojiId::default(),
        }
    }

    // Ported from td/telegram/MessageEntity.h,
    // MessageEntity::MessageEntity(int32 offset, int32 length, UserId user_id).
    pub(crate) fn with_user_id(offset: i32, length: i32, user_id: UserId) -> Self {
        Self {
            user_id,
            ..Self::new(Type::MentionName, offset, length, Vec::new())
        }
    }

    // Ported from td/telegram/MessageEntity.h,
    // MessageEntity::MessageEntity(Type type, int32 offset, int32 length,
    //     int32 media_timestamp).
    fn with_media_timestamp(r#type: Type, offset: i32, length: i32, media_timestamp: i32) -> Self {
        Self {
            media_timestamp,
            ..Self::new(r#type, offset, length, Vec::new())
        }
    }

    // Ported from td/telegram/MessageEntity.h,
    // MessageEntity::MessageEntity(Type type, int32 offset, int32 length,
    //     CustomEmojiId custom_emoji_id).
    pub(crate) fn with_custom_emoji_id(
        r#type: Type,
        offset: i32,
        length: i32,
        custom_emoji_id: CustomEmojiId,
    ) -> Self {
        Self {
            custom_emoji_id,
            ..Self::new(r#type, offset, length, Vec::new())
        }
    }

    // Ported from td/telegram/MessageEntity.h,
    // MessageEntity::MessageEntity(Type type, int32 offset, int32 length,
    //     FormattedDate date).
    pub(crate) fn with_date(r#type: Type, offset: i32, length: i32, date: FormattedDate) -> Self {
        Self {
            date,
            ..Self::new(r#type, offset, length, Vec::new())
        }
    }
}

// Ported from td/telegram/MessageEntity.h, MessageEntity::operator==().
impl PartialEq for MessageEntity {
    fn eq(&self, other: &Self) -> bool {
        self.offset == other.offset
            && self.length == other.length
            && self.r#type == other.r#type
            && self.media_timestamp == other.media_timestamp
            && self.date == other.date
            && self.argument == other.argument
            && self.user_id == other.user_id
            && self.custom_emoji_id == other.custom_emoji_id
    }
}

// Rust's ordering traits must agree with ==, which compares every field, so the
// order is a method.
impl MessageEntity {
    // Ported from td/telegram/MessageEntity.h, MessageEntity::operator<().
    pub(crate) fn less(&self, other: &Self) -> bool {
        if self.offset != other.offset {
            return self.offset < other.offset;
        }
        if self.length != other.length {
            return self.length > other.length;
        }
        let priority = Self::get_type_priority(self.r#type);
        let other_priority = Self::get_type_priority(other.r#type);
        priority < other_priority
    }
}

// Ported from td/telegram/MessageEntity.h, FormattedText.
#[derive(Debug, Default)]
pub(crate) struct FormattedText {
    pub(crate) text: Vec<u8>,
    pub(crate) entities: Vec<MessageEntity>,
}

// Ported from td/telegram/MessageEntity.cpp,
// priorities in MessageEntity::get_type_priority().
const PRIORITIES: [(Type, i32); Type::Size as usize] = [
    (Type::Mention, 50),
    (Type::Hashtag, 50),
    (Type::BotCommand, 50),
    (Type::Url, 50),
    (Type::EmailAddress, 50),
    (Type::Bold, 90),
    (Type::Italic, 91),
    (Type::Code, 20),
    (Type::Pre, 11),
    (Type::PreCode, 10),
    (Type::TextUrl, 49),
    (Type::MentionName, 49),
    (Type::Cashtag, 50),
    (Type::PhoneNumber, 50),
    (Type::Underline, 92),
    (Type::Strikethrough, 93),
    (Type::BlockQuote, 0),
    (Type::BankCardNumber, 50),
    (Type::MediaTimestamp, 50),
    (Type::Spoiler, 94),
    (Type::CustomEmoji, 99),
    (Type::ExpandableBlockQuote, 0),
    (Type::FormattedDate, 30),
    (Type::TonAddress, 50),
];

impl MessageEntity {
    // Ported from td/telegram/MessageEntity.cpp,
    // MessageEntity::get_type_priority().
    fn get_type_priority(r#type: Type) -> i32 {
        // Type::Size, which no entity takes, reads past upstream's table, where
        // the port answers 0.
        PRIORITIES
            .get(r#type as usize)
            .map_or(0, |&(_, priority)| priority)
    }
}

// Ported from td/telegram/MessageEntity.cpp,
// operator<<(StringBuilder &string_builder,
//     const MessageEntity::Type &message_entity_type).
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Type::Mention => "Mention",
            Type::Hashtag => "Hashtag",
            Type::BotCommand => "BotCommand",
            Type::Url => "Url",
            Type::EmailAddress => "EmailAddress",
            Type::Bold => "Bold",
            Type::Italic => "Italic",
            Type::Underline => "Underline",
            Type::Strikethrough => "Strikethrough",
            Type::BlockQuote => "BlockQuote",
            Type::Code => "Code",
            Type::Pre => "Pre",
            Type::PreCode => "PreCode",
            Type::TextUrl => "TextUrl",
            Type::MentionName => "MentionName",
            Type::Cashtag => "Cashtag",
            Type::PhoneNumber => "PhoneNumber",
            Type::BankCardNumber => "BankCardNumber",
            Type::MediaTimestamp => "MediaTimestamp",
            Type::Spoiler => "Spoiler",
            Type::CustomEmoji => "CustomEmoji",
            Type::ExpandableBlockQuote => "ExpandableBlockQuote",
            Type::FormattedDate => "Date",
            Type::TonAddress => "TonAddress",
            Type::Size => "Impossible",
        })
    }
}

impl MessageEntity {
    // Ported from td/telegram/MessageEntity.cpp,
    // MessageEntity::get_text_entity_type_object().
    fn get_text_entity_type_object(
        &self,
        user_manager: Option<&UserManager>,
    ) -> Option<TextEntityType> {
        match self.r#type {
            Type::Mention => Some(TextEntityType::TextEntityTypeMention),
            Type::Hashtag => Some(TextEntityType::TextEntityTypeHashtag),
            Type::BotCommand => Some(TextEntityType::TextEntityTypeBotCommand),
            Type::Url => Some(TextEntityType::TextEntityTypeUrl),
            Type::EmailAddress => Some(TextEntityType::TextEntityTypeEmailAddress),
            Type::Bold => Some(TextEntityType::TextEntityTypeBold),
            Type::Italic => Some(TextEntityType::TextEntityTypeItalic),
            Type::Underline => Some(TextEntityType::TextEntityTypeUnderline),
            Type::Strikethrough => Some(TextEntityType::TextEntityTypeStrikethrough),
            Type::BlockQuote => Some(TextEntityType::TextEntityTypeBlockQuote),
            Type::Code => Some(TextEntityType::TextEntityTypeCode),
            Type::Pre => Some(TextEntityType::TextEntityTypePre),
            Type::PreCode => Some(TextEntityType::TextEntityTypePreCode {
                language: self.argument.clone(),
            }),
            Type::TextUrl => Some(TextEntityType::TextEntityTypeTextUrl {
                url: self.argument.clone(),
            }),
            Type::MentionName => Some(TextEntityType::TextEntityTypeMentionName {
                user_id: match user_manager {
                    None => self.user_id.get(),
                    Some(user_manager) => user_manager.get_user_id_object(self.user_id),
                },
            }),
            Type::Cashtag => Some(TextEntityType::TextEntityTypeCashtag),
            Type::PhoneNumber => Some(TextEntityType::TextEntityTypePhoneNumber),
            Type::BankCardNumber => Some(TextEntityType::TextEntityTypeBankCardNumber),
            Type::MediaTimestamp => Some(TextEntityType::TextEntityTypeMediaTimestamp {
                media_timestamp: self.media_timestamp,
            }),
            Type::Spoiler => Some(TextEntityType::TextEntityTypeSpoiler),
            Type::CustomEmoji => Some(TextEntityType::TextEntityTypeCustomEmoji {
                custom_emoji_id: self.custom_emoji_id.get(),
            }),
            Type::ExpandableBlockQuote => Some(TextEntityType::TextEntityTypeExpandableBlockQuote),
            Type::FormattedDate => Some(TextEntityType::TextEntityTypeDateTime {
                unix_time: self.date.get_date(),
                formatting_type: self.date.get_date_time_formatting_type_object(),
            }),
            Type::TonAddress => Some(TextEntityType::TextEntityTypeTonAddress),
            Type::Size => None,
        }
    }

    // Ported from td/telegram/MessageEntity.cpp,
    // MessageEntity::get_text_entity_object().
    fn get_text_entity_object(&self, user_manager: Option<&UserManager>) -> td_api::TextEntity {
        td_api::TextEntity {
            offset: self.offset,
            length: self.length,
            r#type: self.get_text_entity_type_object(user_manager),
        }
    }
}

// Ported from td/telegram/MessageEntity.cpp, get_text_entities_object().
fn get_text_entities_object(
    user_manager: Option<&UserManager>,
    entities: &[MessageEntity],
    skip_bot_commands: bool,
    max_media_timestamp: i32,
) -> Vec<Option<td_api::TextEntity>> {
    let mut result = Vec::with_capacity(entities.len());

    for entity in entities {
        if skip_bot_commands && entity.r#type == Type::BotCommand {
            continue;
        }
        if entity.r#type == Type::MediaTimestamp && max_media_timestamp < entity.media_timestamp {
            continue;
        }
        let entity_object = entity.get_text_entity_object(user_manager);
        if entity_object.r#type.is_some() {
            result.push(Some(entity_object));
        }
    }

    result
}

// Ported from td/telegram/MessageEntity.cpp, get_formatted_text_object().
pub(crate) fn get_formatted_text_object(
    user_manager: Option<&UserManager>,
    text: &FormattedText,
    skip_bot_commands: bool,
    max_media_timestamp: i32,
) -> td_api::FormattedText {
    td_api::FormattedText {
        text: text.text.clone(),
        entities: get_text_entities_object(
            user_manager,
            &text.entities,
            skip_bot_commands,
            max_media_timestamp,
        ),
    }
}

// Ported from td/telegram/MessageEntity.cpp, remove_empty_entities().
fn remove_empty_entities(entities: &mut Vec<MessageEntity>) {
    remove_if(entities, |entity| {
        if entity.length <= 0 {
            return true;
        }
        match entity.r#type {
            Type::TextUrl => entity.argument.is_empty(),
            Type::MentionName => !entity.user_id.is_valid(),
            Type::CustomEmoji => !entity.custom_emoji_id.is_valid(),
            Type::FormattedDate => !entity.date.is_valid(),
            Type::Mention
            | Type::Hashtag
            | Type::BotCommand
            | Type::Url
            | Type::EmailAddress
            | Type::Bold
            | Type::Italic
            | Type::Code
            | Type::Pre
            | Type::PreCode
            | Type::Cashtag
            | Type::PhoneNumber
            | Type::Underline
            | Type::Strikethrough
            | Type::BlockQuote
            | Type::BankCardNumber
            | Type::MediaTimestamp
            | Type::Spoiler
            | Type::ExpandableBlockQuote
            | Type::TonAddress
            | Type::Size => false,
        }
    });
}

// Ported from td/telegram/MessageEntity.cpp, text_length().
fn text_length(text: &[u8]) -> i32 {
    // Upstream's narrow_cast aborts on a length past i32::MAX, which no text
    // under the server's caps reaches.
    i32::try_from(utf8_utf16_length(text)).unwrap_or(i32::MAX)
}

// Ported from td/telegram/MessageEntity.cpp, sort_entities().
fn sort_entities(entities: &mut [MessageEntity], recorder: &mut Recorder) {
    if entities.is_sorted_by(|a, b| !b.less(a)) {
        return;
    }

    sort(entities, MessageEntity::less, recorder);
}

// Ported from td/telegram/MessageEntity.cpp, get_entity_type_mask().
fn get_entity_type_mask(r#type: Type) -> i32 {
    1_i32.wrapping_shl(r#type as u32)
}

// Ported from td/telegram/MessageEntity.cpp, get_splittable_entities_mask().
fn get_splittable_entities_mask() -> i32 {
    get_entity_type_mask(Type::Bold)
        | get_entity_type_mask(Type::Italic)
        | get_entity_type_mask(Type::Underline)
        | get_entity_type_mask(Type::Strikethrough)
        | get_entity_type_mask(Type::Spoiler)
}

// Ported from td/telegram/MessageEntity.cpp, get_blockquote_entities_mask().
fn get_blockquote_entities_mask() -> i32 {
    get_entity_type_mask(Type::BlockQuote) | get_entity_type_mask(Type::ExpandableBlockQuote)
}

// Ported from td/telegram/MessageEntity.cpp, get_continuous_entities_mask().
fn get_continuous_entities_mask() -> i32 {
    get_entity_type_mask(Type::Mention)
        | get_entity_type_mask(Type::Hashtag)
        | get_entity_type_mask(Type::BotCommand)
        | get_entity_type_mask(Type::Url)
        | get_entity_type_mask(Type::EmailAddress)
        | get_entity_type_mask(Type::TextUrl)
        | get_entity_type_mask(Type::MentionName)
        | get_entity_type_mask(Type::Cashtag)
        | get_entity_type_mask(Type::PhoneNumber)
        | get_entity_type_mask(Type::BankCardNumber)
        | get_entity_type_mask(Type::MediaTimestamp)
        | get_entity_type_mask(Type::CustomEmoji)
        | get_entity_type_mask(Type::TonAddress)
}

// Ported from td/telegram/MessageEntity.cpp, get_pre_entities_mask().
fn get_pre_entities_mask() -> i32 {
    get_entity_type_mask(Type::Pre)
        | get_entity_type_mask(Type::Code)
        | get_entity_type_mask(Type::PreCode)
        | get_entity_type_mask(Type::FormattedDate)
}

// Ported from td/telegram/MessageEntity.cpp, get_user_entities_mask().
fn get_user_entities_mask() -> i32 {
    get_splittable_entities_mask()
        | get_blockquote_entities_mask()
        | get_entity_type_mask(Type::TextUrl)
        | get_entity_type_mask(Type::MentionName)
        | get_entity_type_mask(Type::CustomEmoji)
        | get_pre_entities_mask()
}

// Ported from td/telegram/MessageEntity.cpp, is_splittable_entity().
fn is_splittable_entity(r#type: Type) -> bool {
    (get_entity_type_mask(r#type) & get_splittable_entities_mask()) != 0
}

// Ported from td/telegram/MessageEntity.cpp, is_blockquote_entity().
fn is_blockquote_entity(r#type: Type) -> bool {
    (get_entity_type_mask(r#type) & get_blockquote_entities_mask()) != 0
}

// Ported from td/telegram/MessageEntity.cpp, is_continuous_entity().
fn is_continuous_entity(r#type: Type) -> bool {
    (get_entity_type_mask(r#type) & get_continuous_entities_mask()) != 0
}

// Ported from td/telegram/MessageEntity.cpp, is_pre_entity().
fn is_pre_entity(r#type: Type) -> bool {
    (get_entity_type_mask(r#type) & get_pre_entities_mask()) != 0
}

// Ported from td/telegram/MessageEntity.cpp, is_user_entity().
fn is_user_entity(r#type: Type) -> bool {
    (get_entity_type_mask(r#type) & get_user_entities_mask()) != 0
}

// Ported from td/telegram/MessageEntity.cpp, SPLITTABLE_ENTITY_TYPE_COUNT.
const SPLITTABLE_ENTITY_TYPE_COUNT: usize = 5;

// Ported from td/telegram/MessageEntity.cpp,
// get_splittable_entity_type_index().
fn get_splittable_entity_type_index(r#type: Type) -> usize {
    let index = if (r#type as i32) <= (Type::Bold as i32).wrapping_add(1) {
        (r#type as i32).wrapping_sub(Type::Bold as i32)
    } else if (r#type as i32) <= (Type::Underline as i32).wrapping_add(1) {
        (r#type as i32)
            .wrapping_sub(Type::Underline as i32)
            .wrapping_add(2)
    } else {
        4
    };
    // Only a splittable type comes here, so the index is never negative.
    usize::try_from(index).unwrap_or(usize::MAX)
}

// Ported from td/telegram/MessageEntity.cpp, are_entities_valid().
fn are_entities_valid(entities: &[MessageEntity]) -> bool {
    if entities.is_empty() {
        return true;
    }

    let mut end_pos = [-1_i32; SPLITTABLE_ENTITY_TYPE_COUNT];
    let mut nested_entities_stack: Vec<&MessageEntity> = Vec::new();
    let mut nested_entity_type_mask: i32 = 0;
    for entity in entities {
        while let Some(&back) = nested_entities_stack.last() {
            if entity.offset < back.offset.wrapping_add(back.length) {
                break;
            }
            nested_entity_type_mask =
                nested_entity_type_mask.wrapping_sub(get_entity_type_mask(back.r#type));
            nested_entities_stack.pop();
        }

        if let Some(&back) = nested_entities_stack.last() {
            if entity.offset.wrapping_add(entity.length) > back.offset.wrapping_add(back.length) {
                return false;
            }
            if (nested_entity_type_mask & get_entity_type_mask(entity.r#type)) != 0 {
                return false;
            }
            let parent_type = back.r#type;
            if is_pre_entity(parent_type) {
                return false;
            }
            if is_pre_entity(entity.r#type)
                && (nested_entity_type_mask & !get_blockquote_entities_mask()) != 0
            {
                return false;
            }
            if (is_continuous_entity(entity.r#type) || is_blockquote_entity(entity.r#type))
                && (nested_entity_type_mask & get_continuous_entities_mask()) != 0
            {
                return false;
            }
            if is_blockquote_entity(entity.r#type)
                && (nested_entity_type_mask & get_blockquote_entities_mask()) != 0
            {
                return false;
            }
            if (nested_entity_type_mask & get_splittable_entities_mask()) != 0 {
                // The previous nested entity may need splitting for
                // consistency, short of better merging of entities.
                return false;
            }
        }

        if is_splittable_entity(entity.r#type) {
            let index = get_splittable_entity_type_index(entity.r#type);
            if let Some(end) = end_pos.get_mut(index) {
                if *end >= entity.offset {
                    // The entities can be merged.
                    return false;
                }
                *end = entity.offset.wrapping_add(entity.length);
            }
        }
        nested_entities_stack.push(entity);
        nested_entity_type_mask =
            nested_entity_type_mask.wrapping_add(get_entity_type_mask(entity.r#type));
    }
    true
}

// Ported from td/telegram/MessageEntity.cpp, remove_intersecting_entities().
fn remove_intersecting_entities(entities: &mut Vec<MessageEntity>) {
    let mut last_entity_end: i32 = 0;
    entities.retain(|entity| {
        if entity.offset >= last_entity_end {
            last_entity_end = entity.offset.wrapping_add(entity.length);
            return true;
        }
        false
    });
}

// Ported from td/telegram/MessageEntity.cpp,
// remove_entities_intersecting_blockquote().
//
// Both vectors are sorted, and no two entities of one vector overlap.
fn remove_entities_intersecting_blockquote(
    entities: &mut Vec<MessageEntity>,
    blockquote_entities: &[MessageEntity],
) {
    if blockquote_entities.is_empty() {
        return;
    }

    let mut blockquote_it: usize = 0;
    entities.retain(|entity| {
        while let Some(blockquote) = blockquote_entities.get(blockquote_it) {
            if is_blockquote_entity(blockquote.r#type)
                && blockquote.offset.wrapping_add(blockquote.length) > entity.offset
            {
                break;
            }
            blockquote_it = blockquote_it.wrapping_add(1);
        }
        let Some(blockquote) = blockquote_entities.get(blockquote_it) else {
            return true;
        };
        let blockquote_end = blockquote.offset.wrapping_add(blockquote.length);
        let entity_end = entity.offset.wrapping_add(entity.length);
        !(blockquote_end < entity_end
            || (entity.offset < blockquote.offset && blockquote.offset < entity_end))
    });
}

// Ported from td/telegram/MessageEntity.cpp, find_entities(),
// without its matchers.
fn find_entities(
    _text: &[u8],
    _skip_bot_commands: bool,
    _skip_media_timestamps: bool,
) -> Vec<MessageEntity> {
    // The entities found in a text stay out of a verdict.
    Vec::new()
}

// Ported from td/telegram/MessageEntity.cpp, find_media_timestamp_entities(),
// without its matcher.
fn find_media_timestamp_entities(_text: &[u8]) -> Vec<MessageEntity> {
    Vec::new()
}

// Ported from td/telegram/MessageEntity.cpp, merge_entities().
fn merge_entities(
    old_entities: Vec<MessageEntity>,
    new_entities: Vec<MessageEntity>,
) -> Vec<MessageEntity> {
    if new_entities.is_empty() {
        return old_entities;
    }
    if old_entities.is_empty() {
        return new_entities;
    }

    let mut result = Vec::with_capacity(old_entities.len().wrapping_add(new_entities.len()));

    let mut new_it = new_entities.into_iter().peekable();
    for old_entity in old_entities {
        while let Some(new_entity) = new_it.next_if(|new_entity| {
            new_entity.offset.wrapping_add(new_entity.length) <= old_entity.offset
        }) {
            result.push(new_entity);
        }
        let old_entity_end = old_entity.offset.wrapping_add(old_entity.length);
        result.push(old_entity);
        while new_it
            .next_if(|new_entity| new_entity.offset < old_entity_end)
            .is_some()
        {}
    }
    result.extend(new_it);

    result
}

// Ported from td/telegram/MessageEntity.cpp, parse_markdown().
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the port has no caller outside the tests yet")
)]
pub(crate) fn parse_markdown(
    text: &mut Vec<u8>,
    recorder: &mut Recorder,
) -> Result<Vec<MessageEntity>> {
    let mut result_size: usize = 0;
    let mut entities = Vec::new();
    let size = text.len();
    let mut utf16_offset: i32 = 0;
    let mut i: usize = 0;
    while i < size {
        'body: {
            let c = c_str_at(text, i);
            let next = c_str_at(text, i.wrapping_add(1));
            if c == b'\\' && (next == b'_' || next == b'*' || next == b'`' || next == b'[') {
                i = i.wrapping_add(1);
                let escaped = c_str_at(text, i);
                if let Some(slot) = text.get_mut(result_size) {
                    *slot = escaped;
                }
                result_size = result_size.wrapping_add(1);
                utf16_offset = utf16_offset.wrapping_add(1);
                break 'body;
            }
            if c != b'_' && c != b'*' && c != b'`' && c != b'[' {
                if is_utf8_character_first_code_unit(c) {
                    // A character of four bytes takes a surrogate pair.
                    utf16_offset = utf16_offset
                        .wrapping_add(1)
                        .wrapping_add(i32::from(c >= 0xf0));
                }
                if let Some(slot) = text.get_mut(result_size) {
                    *slot = c;
                }
                result_size = result_size.wrapping_add(1);
                break 'body;
            }

            let begin_pos = i;
            let mut end_character = c;
            let mut is_pre = false;
            if c == b'[' {
                end_character = b']';
            }

            i = i.wrapping_add(1);

            let mut language = Vec::new();
            if c == b'`' && c_str_at(text, i) == b'`' && c_str_at(text, i.wrapping_add(1)) == b'`' {
                i = i.wrapping_add(2);
                is_pre = true;
                let mut language_end = i;
                while !is_space(c_str_at(text, language_end))
                    && c_str_at(text, language_end) != b'`'
                {
                    language_end = language_end.wrapping_add(1);
                }
                if i != language_end && language_end < size && c_str_at(text, language_end) != b'`'
                {
                    language = text.get(i..language_end).unwrap_or_default().to_vec();
                    i = language_end;
                }
                let first = c_str_at(text, i);
                if first == b'\n' || first == b'\r' {
                    let second = c_str_at(text, i.wrapping_add(1));
                    if (second == b'\n' || second == b'\r') && first != second {
                        i = i.wrapping_add(2);
                    } else {
                        i = i.wrapping_add(1);
                    }
                }
            }

            let entity_offset = utf16_offset;
            while i < size
                && (c_str_at(text, i) != end_character
                    || (is_pre
                        && !(c_str_at(text, i.wrapping_add(1)) == b'`'
                            && c_str_at(text, i.wrapping_add(2)) == b'`')))
            {
                let cur_ch = c_str_at(text, i);
                if is_utf8_character_first_code_unit(cur_ch) {
                    utf16_offset = utf16_offset
                        .wrapping_add(1)
                        .wrapping_add(i32::from(cur_ch >= 0xf0));
                }
                if let Some(slot) = text.get_mut(result_size) {
                    *slot = cur_ch;
                }
                result_size = result_size.wrapping_add(1);
                i = i.wrapping_add(1);
            }
            if i == size {
                return Err(Status::error(
                    400,
                    format!("Can't find end of the entity starting at byte offset {begin_pos}"),
                ));
            }

            if entity_offset != utf16_offset {
                let entity_length = utf16_offset.wrapping_sub(entity_offset);
                match c {
                    b'_' => entities.push(MessageEntity::new(
                        Type::Italic,
                        entity_offset,
                        entity_length,
                        Vec::new(),
                    )),
                    b'*' => entities.push(MessageEntity::new(
                        Type::Bold,
                        entity_offset,
                        entity_length,
                        Vec::new(),
                    )),
                    b'[' => {
                        let mut url;
                        if c_str_at(text, i.wrapping_add(1)) != b'(' {
                            // The parse has already written over these bytes,
                            // so the URL shifts by each byte of markup before
                            // it, as on the pinned server.
                            url = text
                                .get(begin_pos.wrapping_add(1)..i)
                                .unwrap_or_default()
                                .to_vec();
                        } else {
                            i = i.wrapping_add(2);
                            url = Vec::new();
                            while i < size && c_str_at(text, i) != b')' {
                                url.push(c_str_at(text, i));
                                i = i.wrapping_add(1);
                            }
                        }
                        let user_id = get_link_user_id(&url);
                        if user_id.is_valid() {
                            entities.push(MessageEntity::with_user_id(
                                entity_offset,
                                entity_length,
                                user_id,
                            ));
                        } else {
                            url = get_checked_link(&url, false, false, recorder);
                            if !url.is_empty() {
                                entities.push(MessageEntity::new(
                                    Type::TextUrl,
                                    entity_offset,
                                    entity_length,
                                    url,
                                ));
                            }
                        }
                    }
                    b'`' => {
                        if is_pre {
                            if language.is_empty() {
                                entities.push(MessageEntity::new(
                                    Type::Pre,
                                    entity_offset,
                                    entity_length,
                                    Vec::new(),
                                ));
                            } else {
                                entities.push(MessageEntity::new(
                                    Type::PreCode,
                                    entity_offset,
                                    entity_length,
                                    language,
                                ));
                            }
                        } else {
                            entities.push(MessageEntity::new(
                                Type::Code,
                                entity_offset,
                                entity_length,
                                Vec::new(),
                            ));
                        }
                    }
                    _ => {}
                }
            }
            if is_pre {
                i = i.wrapping_add(2);
            }
        }
        i = i.wrapping_add(1);
    }
    text.truncate(result_size);
    Ok(entities)
}

// Ported from td/telegram/MessageEntity.cpp, parse_markdown_v2().
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the port has no caller outside the tests yet")
)]
pub(crate) fn parse_markdown_v2(
    text: &mut Vec<u8>,
    recorder: &mut Recorder,
) -> Result<Vec<MessageEntity>> {
    // Ported from td/telegram/MessageEntity.cpp,
    // EntityInfo in parse_markdown_v2().
    struct EntityInfo {
        r#type: Type,
        argument: Vec<u8>,
        entity_offset: i32,
        entity_byte_offset: usize,
        entity_begin_pos: usize,
    }

    let reserved = |c: u8| {
        Status::error(
            400,
            [
                b"Character '".as_slice(),
                &[c],
                b"' is reserved and must be escaped with the preceding '\\'",
            ]
            .concat(),
        )
    };
    let cannot_find_end = |info: &EntityInfo| {
        Status::error(
            400,
            format!(
                "Can't find end of {} entity at byte offset {}",
                info.r#type, info.entity_byte_offset
            ),
        )
    };

    let mut result_size: usize = 0;
    let mut entities = Vec::new();
    let mut utf16_offset: i32 = 0;

    let mut nested_entities: Vec<EntityInfo> = Vec::new();

    let mut have_blockquote = false;
    let mut can_start_blockquote = true;
    let mut i: usize = 0;
    while i < text.len() {
        'body: {
            let c = c_str_at(text, i);
            let next = c_str_at(text, i.wrapping_add(1));
            if c == b'\\' && next > 0 && next <= 126 {
                i = i.wrapping_add(1);
                utf16_offset = utf16_offset.wrapping_add(1);
                let escaped = c_str_at(text, i);
                if let Some(slot) = text.get_mut(result_size) {
                    *slot = escaped;
                }
                result_size = result_size.wrapping_add(1);
                if escaped != b'\r' {
                    can_start_blockquote = escaped == b'\n';
                }
                break 'body;
            }

            let mut reserved_characters: &[u8] = b"_*[]()~`>#+-=|{}.!\n";
            if let Some(back) = nested_entities.last() {
                match back.r#type {
                    Type::Code | Type::Pre | Type::PreCode => reserved_characters = b"`",
                    Type::Mention
                    | Type::Hashtag
                    | Type::BotCommand
                    | Type::Url
                    | Type::EmailAddress
                    | Type::Bold
                    | Type::Italic
                    | Type::TextUrl
                    | Type::MentionName
                    | Type::Cashtag
                    | Type::PhoneNumber
                    | Type::Underline
                    | Type::Strikethrough
                    | Type::BlockQuote
                    | Type::BankCardNumber
                    | Type::MediaTimestamp
                    | Type::Spoiler
                    | Type::CustomEmoji
                    | Type::ExpandableBlockQuote
                    | Type::FormattedDate
                    | Type::TonAddress
                    | Type::Size => {}
                }
            }

            if !reserved_characters.contains(&c) {
                if is_utf8_character_first_code_unit(c) {
                    // A character of four bytes takes a surrogate pair.
                    utf16_offset = utf16_offset
                        .wrapping_add(1)
                        .wrapping_add(i32::from(c >= 0xf0));
                    if c != b'\r' {
                        can_start_blockquote = false;
                    }
                }
                if let Some(slot) = text.get_mut(result_size) {
                    *slot = c;
                }
                result_size = result_size.wrapping_add(1);
                break 'body;
            }

            let is_end_of_an_entity = match nested_entities.last() {
                None => false,
                Some(_)
                    if have_blockquote
                        && c == b'\n'
                        && (i.wrapping_add(1) == text.len() || next != b'>') =>
                {
                    true
                }
                Some(back) => match back.r#type {
                    Type::Bold => c == b'*',
                    Type::Italic => c == b'_' && next != b'_',
                    Type::Code => c == b'`',
                    Type::Pre | Type::PreCode => {
                        c == b'`' && next == b'`' && c_str_at(text, i.wrapping_add(2)) == b'`'
                    }
                    Type::TextUrl => c == b']',
                    Type::Underline => c == b'_' && next == b'_',
                    Type::Strikethrough => c == b'~',
                    Type::Spoiler => c == b'|' && next == b'|',
                    Type::CustomEmoji => c == b']',
                    Type::BlockQuote => false,
                    Type::Mention
                    | Type::Hashtag
                    | Type::BotCommand
                    | Type::Url
                    | Type::EmailAddress
                    | Type::MentionName
                    | Type::Cashtag
                    | Type::PhoneNumber
                    | Type::BankCardNumber
                    | Type::MediaTimestamp
                    | Type::ExpandableBlockQuote
                    | Type::FormattedDate
                    | Type::TonAddress
                    | Type::Size => false,
                },
            };
            if !is_end_of_an_entity {
                let mut argument = Vec::new();
                let entity_byte_offset = i;
                let r#type = match c {
                    b'_' => {
                        if next == b'_' {
                            i = i.wrapping_add(1);
                            Type::Underline
                        } else {
                            Type::Italic
                        }
                    }
                    b'*' => Type::Bold,
                    b'~' => Type::Strikethrough,
                    b'|' if next == b'|' => {
                        i = i.wrapping_add(1);
                        Type::Spoiler
                    }
                    b'[' => Type::TextUrl,
                    b'`' => {
                        if next == b'`' && c_str_at(text, i.wrapping_add(2)) == b'`' {
                            i = i.wrapping_add(3);
                            let mut r#type = Type::Pre;
                            let mut language_end = i;
                            while !is_space(c_str_at(text, language_end))
                                && c_str_at(text, language_end) != b'`'
                            {
                                language_end = language_end.wrapping_add(1);
                            }
                            if i != language_end
                                && language_end < text.len()
                                && c_str_at(text, language_end) != b'`'
                            {
                                r#type = Type::PreCode;
                                argument = text.get(i..language_end).unwrap_or_default().to_vec();
                                i = language_end;
                            }
                            let first = c_str_at(text, i);
                            if first == b'\n' || first == b'\r' {
                                let second = c_str_at(text, i.wrapping_add(1));
                                if (second == b'\n' || second == b'\r') && first != second {
                                    i = i.wrapping_add(2);
                                } else {
                                    i = i.wrapping_add(1);
                                }
                            }

                            i = i.wrapping_sub(1);
                            r#type
                        } else {
                            Type::Code
                        }
                    }
                    b'!' if next == b'[' => {
                        i = i.wrapping_add(1);
                        Type::CustomEmoji
                    }
                    b'\n' => {
                        utf16_offset = utf16_offset.wrapping_add(1);
                        if let Some(slot) = text.get_mut(result_size) {
                            *slot = b'\n';
                        }
                        result_size = result_size.wrapping_add(1);
                        can_start_blockquote = true;
                        Type::Size
                    }
                    b'>' if can_start_blockquote => {
                        if have_blockquote {
                            Type::Size
                        } else {
                            have_blockquote = true;
                            Type::BlockQuote
                        }
                    }
                    _ => return Err(reserved(c)),
                };
                if r#type == Type::Size {
                    break 'body;
                }
                nested_entities.push(EntityInfo {
                    r#type,
                    argument,
                    entity_offset: utf16_offset,
                    entity_byte_offset,
                    entity_begin_pos: result_size,
                });
            } else {
                let Some(back) = nested_entities.last() else {
                    break 'body;
                };
                let mut r#type = back.r#type;
                if c == b'\n' && r#type != Type::BlockQuote {
                    if r#type != Type::Spoiler
                        || !(back.entity_byte_offset == i.wrapping_sub(2)
                            || (back.entity_byte_offset == i.wrapping_sub(3)
                                && result_size != 0
                                && c_str_at(text, result_size.wrapping_sub(1)) == b'\r'))
                    {
                        return Err(cannot_find_end(back));
                    }
                    nested_entities.pop();
                    let Some(back) = nested_entities.last() else {
                        break 'body;
                    };
                    r#type = back.r#type;
                    if r#type != Type::BlockQuote {
                        return Err(cannot_find_end(back));
                    }
                    r#type = Type::ExpandableBlockQuote;
                }
                let Some(back) = nested_entities.last_mut() else {
                    break 'body;
                };
                let mut argument = mem::take(&mut back.argument);
                let entity_offset = back.entity_offset;
                let entity_begin_pos = back.entity_begin_pos;
                let mut user_id = UserId::default();
                let mut custom_emoji_id = CustomEmojiId::default();
                let mut skip_entity = utf16_offset == entity_offset;
                let mut date = FormattedDate::default();
                match r#type {
                    Type::Bold | Type::Italic | Type::Code | Type::Strikethrough => {}
                    Type::Underline | Type::Spoiler => {
                        i = i.wrapping_add(1);
                    }
                    Type::Pre | Type::PreCode => {
                        i = i.wrapping_add(2);
                    }
                    Type::TextUrl => {
                        let mut url;
                        if next != b'(' {
                            // Each link that takes its text copies it here,
                            // and links nest without limit, so the work grows
                            // with their depth times the text's length,
                            // quadratic under the server's 32,768-byte cap.
                            url = text
                                .get(entity_begin_pos..result_size)
                                .unwrap_or_default()
                                .to_vec();
                        } else {
                            i = i.wrapping_add(2);
                            let url_begin_pos = i;
                            url = Vec::new();
                            while i < text.len() && c_str_at(text, i) != b')' {
                                let after = c_str_at(text, i.wrapping_add(1));
                                if c_str_at(text, i) == b'\\' && after > 0 && after <= 126 {
                                    url.push(after);
                                    i = i.wrapping_add(2);
                                    continue;
                                }
                                url.push(c_str_at(text, i));
                                i = i.wrapping_add(1);
                            }
                            if c_str_at(text, i) != b')' {
                                return Err(Status::error(
                                    400,
                                    format!(
                                        "Can't find end of a URL at byte offset {url_begin_pos}"
                                    ),
                                ));
                            }
                        }
                        user_id = get_link_user_id(&url);
                        if !user_id.is_valid() {
                            url = get_checked_link(&url, false, false, recorder);
                            if url.is_empty() {
                                skip_entity = true;
                            } else {
                                argument = url;
                            }
                        }
                    }
                    Type::CustomEmoji => {
                        if next != b'(' {
                            return Err(Status::error(
                                400,
                                "The entity must contain a tg://emoji or tg://time URL",
                            ));
                        }
                        i = i.wrapping_add(2);
                        let mut url = Vec::new();
                        let url_begin_pos = i;
                        while i < text.len() && c_str_at(text, i) != b')' {
                            let after = c_str_at(text, i.wrapping_add(1));
                            if c_str_at(text, i) == b'\\' && after > 0 && after <= 126 {
                                url.push(after);
                                i = i.wrapping_add(2);
                                continue;
                            }
                            url.push(c_str_at(text, i));
                            i = i.wrapping_add(1);
                        }
                        if c_str_at(text, i) != b')' {
                            return Err(Status::error(
                                400,
                                format!("Can't find end of a URL at byte offset {url_begin_pos}"),
                            ));
                        }
                        match get_link_custom_emoji_id(&url) {
                            Ok(id) => custom_emoji_id = id,
                            Err(_) => match get_link_formatted_date(&url) {
                                Ok(formatted_date) => {
                                    date = formatted_date;
                                    r#type = Type::FormattedDate;
                                }
                                Err(_) => {
                                    return Err(Status::error(
                                        400,
                                        "Invalid tg://emoji or tg://time URL specified",
                                    ));
                                }
                            },
                        }
                    }
                    Type::BlockQuote | Type::ExpandableBlockQuote => {
                        have_blockquote = false;
                        let current = c_str_at(text, i);
                        if let Some(slot) = text.get_mut(result_size) {
                            *slot = current;
                        }
                        result_size = result_size.wrapping_add(1);
                        can_start_blockquote = true;
                        utf16_offset = utf16_offset.wrapping_add(1);
                        skip_entity = false;
                    }
                    Type::Mention
                    | Type::Hashtag
                    | Type::BotCommand
                    | Type::Url
                    | Type::EmailAddress
                    | Type::MentionName
                    | Type::Cashtag
                    | Type::PhoneNumber
                    | Type::BankCardNumber
                    | Type::MediaTimestamp
                    | Type::FormattedDate
                    | Type::TonAddress
                    | Type::Size => {}
                }

                if !skip_entity {
                    let entity_length = utf16_offset.wrapping_sub(entity_offset);
                    if user_id.is_valid() {
                        entities.push(MessageEntity::with_user_id(
                            entity_offset,
                            entity_length,
                            user_id,
                        ));
                    } else if custom_emoji_id.is_valid() {
                        entities.push(MessageEntity::with_custom_emoji_id(
                            r#type,
                            entity_offset,
                            entity_length,
                            custom_emoji_id,
                        ));
                    } else if date.is_valid() {
                        entities.push(MessageEntity::with_date(
                            r#type,
                            entity_offset,
                            entity_length,
                            date,
                        ));
                    } else {
                        entities.push(MessageEntity::new(
                            r#type,
                            entity_offset,
                            entity_length,
                            argument,
                        ));
                    }
                }
                nested_entities.pop();
            }
        }
        i = i.wrapping_add(1);
    }
    if have_blockquote {
        let mut r#type = Type::BlockQuote;
        if nested_entities.last().is_some_and(|back| {
            back.r#type == Type::Spoiler && back.entity_byte_offset == text.len().wrapping_sub(2)
        }) {
            nested_entities.pop();
            r#type = Type::ExpandableBlockQuote;
        }
        if let Some(back) = nested_entities
            .last()
            .filter(|back| back.r#type == Type::BlockQuote)
        {
            let entity_offset = back.entity_offset;
            let entity_length = utf16_offset.wrapping_sub(entity_offset);
            if entity_length != 0 {
                entities.push(MessageEntity::new(
                    r#type,
                    entity_offset,
                    entity_length,
                    Vec::new(),
                ));
            }
            nested_entities.pop();
        }
    }
    if let Some(back) = nested_entities.last() {
        return Err(cannot_find_end(back));
    }

    sort_entities(&mut entities, recorder);

    text.truncate(result_size);
    Ok(entities)
}

// Ported from td/telegram/MessageEntity.cpp, decode_html_entity().
fn decode_html_entity(text: &[u8], pos: &mut usize) -> u32 {
    let mut end_pos = pos.wrapping_add(1);
    let mut res: u32 = 0;
    if c_str_at(text, pos.wrapping_add(1)) == b'#' {
        end_pos = end_pos.wrapping_add(1);
        if c_str_at(text, pos.wrapping_add(2)) == b'x'
            || c_str_at(text, pos.wrapping_add(2)) == b'X'
        {
            end_pos = end_pos.wrapping_add(1);
            while is_hex_digit(c_str_at(text, end_pos)) {
                res = res
                    .wrapping_mul(16)
                    .wrapping_add(hex_to_int(c_str_at(text, end_pos)).unsigned_abs());
                end_pos = end_pos.wrapping_add(1);
            }
        } else {
            while is_digit(c_str_at(text, end_pos)) {
                res = res
                    .wrapping_mul(10)
                    .wrapping_add(u32::from(c_str_at(text, end_pos)))
                    .wrapping_sub(u32::from(b'0'));
                end_pos = end_pos.wrapping_add(1);
            }
        }
        if res == 0 || res >= 0x10ffff || end_pos.wrapping_sub(*pos) >= 10 {
            return 0;
        }
    } else {
        while is_alpha(c_str_at(text, end_pos)) {
            end_pos = end_pos.wrapping_add(1);
        }
        let entity = text.get(pos.wrapping_add(1)..end_pos).unwrap_or_default();
        if entity == b"lt" {
            res = u32::from(b'<');
        } else if entity == b"gt" {
            res = u32::from(b'>');
        } else if entity == b"amp" {
            res = u32::from(b'&');
        } else if entity == b"quot" {
            res = u32::from(b'"');
        } else {
            return 0;
        }
    }

    if c_str_at(text, end_pos) == b';' {
        *pos = end_pos.wrapping_add(1);
    } else {
        *pos = end_pos;
    }
    res
}

// Ported from td/telegram/MessageEntity.cpp, parse_html().
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the port has no caller outside the tests yet")
)]
pub(crate) fn parse_html(
    text: &mut Vec<u8>,
    recorder: &mut Recorder,
) -> Result<Vec<MessageEntity>> {
    // Ported from td/telegram/MessageEntity.cpp, EntityInfo in parse_html().
    struct EntityInfo {
        tag_name: Vec<u8>,
        argument: Vec<u8>,
        date: i32,
        entity_offset: i32,
        entity_begin_pos: usize,
    }

    // The parse rewrites the text where it reads it, as upstream's does, so a
    // decoded character goes over the text at the write position.
    let write_utf8_character = |text: &mut Vec<u8>, pos: &mut usize, code: u32| {
        let mut character = Vec::new();
        append_utf8_character_unsafe(&mut character, code);
        for byte in character {
            if let Some(slot) = text.get_mut(*pos) {
                *slot = byte;
            }
            *pos = pos.wrapping_add(1);
        }
    };

    let str_size = text.len();
    let mut result_size: usize = 0;

    let mut entities: Vec<MessageEntity> = Vec::new();
    let mut utf16_offset: i32 = 0;
    let mut need_recheck_utf8 = false;

    let mut nested_entities: Vec<EntityInfo> = Vec::new();

    let mut i: usize = 0;
    while i < str_size {
        'body: {
            let c = c_str_at(text, i);
            if c == b'&' {
                let code = decode_html_entity(text, &mut i);
                if code != 0 {
                    i = i.wrapping_sub(1);
                    utf16_offset = utf16_offset
                        .wrapping_add(1)
                        .wrapping_add(i32::from(code > 0xffff));
                    if (0xd800..=0xdfff).contains(&code) {
                        need_recheck_utf8 = true;
                    }
                    write_utf8_character(text, &mut result_size, code);
                    break 'body;
                }
            }
            if c != b'<' {
                if is_utf8_character_first_code_unit(c) {
                    // A character of four bytes takes a surrogate pair.
                    utf16_offset = utf16_offset
                        .wrapping_add(1)
                        .wrapping_add(i32::from(c >= 0xf0));
                }
                if let Some(slot) = text.get_mut(result_size) {
                    *slot = c;
                }
                result_size = result_size.wrapping_add(1);
                break 'body;
            }

            let begin_pos = i;
            i = i.wrapping_add(1);
            if c_str_at(text, i) != b'/' {
                while !is_space(c_str_at(text, i)) && c_str_at(text, i) != b'>' {
                    i = i.wrapping_add(1);
                }
                if c_str_at(text, i) == 0 {
                    return Err(Status::error(
                        400,
                        format!("Unclosed start tag at byte offset {begin_pos}"),
                    ));
                }

                let tag_name =
                    to_lower_slice(text.get(begin_pos.wrapping_add(1)..i).unwrap_or_default());
                if !matches!(
                    tag_name.as_slice(),
                    b"a" | b"b"
                        | b"strong"
                        | b"i"
                        | b"em"
                        | b"s"
                        | b"strike"
                        | b"del"
                        | b"u"
                        | b"ins"
                        | b"tg-spoiler"
                        | b"tg-emoji"
                        | b"tg-time"
                        | b"span"
                        | b"pre"
                        | b"code"
                        | b"blockquote"
                ) {
                    return Err(Status::error(
                        400,
                        [
                            b"Unsupported start tag \"".as_slice(),
                            &tag_name,
                            format!("\" at byte offset {begin_pos}").as_bytes(),
                        ]
                        .concat(),
                    ));
                }

                let mut argument = Vec::new();
                let mut date: i32 = 0;
                while c_str_at(text, i) != b'>' {
                    while c_str_at(text, i) != 0 && is_space(c_str_at(text, i)) {
                        i = i.wrapping_add(1);
                    }
                    if c_str_at(text, i) == b'>' {
                        break;
                    }
                    let attribute_begin_pos = i;
                    while !is_space(c_str_at(text, i))
                        && c_str_at(text, i) != b'='
                        && c_str_at(text, i) != b'>'
                        && c_str_at(text, i) != b'/'
                        && c_str_at(text, i) != b'"'
                        && c_str_at(text, i) != b'\''
                    {
                        i = i.wrapping_add(1);
                    }
                    let attribute_name = attribute_begin_pos..i;
                    if attribute_name.is_empty() {
                        return Err(Status::error(
                            400,
                            [
                                b"Empty attribute name in the tag \"".as_slice(),
                                &tag_name,
                                format!("\" at byte offset {begin_pos}").as_bytes(),
                            ]
                            .concat(),
                        ));
                    }
                    while c_str_at(text, i) != 0 && is_space(c_str_at(text, i)) {
                        i = i.wrapping_add(1);
                    }
                    if c_str_at(text, i) != b'=' {
                        if c_str_at(text, i) == 0 {
                            return Err(Status::error(
                                400,
                                [
                                    b"Unclosed start tag \"".as_slice(),
                                    &tag_name,
                                    format!("\" at byte offset {begin_pos}").as_bytes(),
                                ]
                                .concat(),
                            ));
                        }
                        if tag_name == b"blockquote"
                            && text.get(attribute_name) == Some(b"expandable".as_slice())
                        {
                            argument = b"1".to_vec();
                        }
                        continue;
                    }
                    i = i.wrapping_add(1);
                    while c_str_at(text, i) != 0 && is_space(c_str_at(text, i)) {
                        i = i.wrapping_add(1);
                    }
                    if c_str_at(text, i) == 0 {
                        return Err(Status::error(
                            400,
                            [
                                b"Unclosed start tag \"".as_slice(),
                                &tag_name,
                                format!("\" at byte offset {begin_pos}").as_bytes(),
                            ]
                            .concat(),
                        ));
                    }

                    let attribute_value;
                    if c_str_at(text, i) != b'\'' && c_str_at(text, i) != b'"' {
                        let token_begin_pos = i;
                        while is_alnum(c_str_at(text, i))
                            || c_str_at(text, i) == b'.'
                            || c_str_at(text, i) == b'-'
                        {
                            i = i.wrapping_add(1);
                        }
                        attribute_value =
                            to_lower_slice(text.get(token_begin_pos..i).unwrap_or_default());

                        if !is_space(c_str_at(text, i)) && c_str_at(text, i) != b'>' {
                            return Err(Status::error(
                                400,
                                format!(
                                    "Unexpected end of name token at byte offset {token_begin_pos}"
                                ),
                            ));
                        }
                    } else {
                        let end_character = c_str_at(text, i);
                        i = i.wrapping_add(1);
                        let mut attribute_end = i;
                        let attribute_begin = attribute_end;
                        while c_str_at(text, i) != end_character && c_str_at(text, i) != 0 {
                            if c_str_at(text, i) == b'&' {
                                let code = decode_html_entity(text, &mut i);
                                if code != 0 {
                                    write_utf8_character(text, &mut attribute_end, code);
                                    continue;
                                }
                            }
                            let current = c_str_at(text, i);
                            if let Some(slot) = text.get_mut(attribute_end) {
                                *slot = current;
                            }
                            attribute_end = attribute_end.wrapping_add(1);
                            i = i.wrapping_add(1);
                        }
                        if c_str_at(text, i) == end_character {
                            i = i.wrapping_add(1);
                        }
                        attribute_value = text
                            .get(attribute_begin..attribute_end)
                            .unwrap_or_default()
                            .to_vec();
                    }
                    if c_str_at(text, i) == 0 {
                        return Err(Status::error(
                            400,
                            format!("Unclosed start tag at byte offset {begin_pos}"),
                        ));
                    }

                    let attribute_name = text.get(attribute_name).unwrap_or_default();
                    if tag_name == b"a" && attribute_name == b"href" {
                        argument = attribute_value;
                    } else if tag_name == b"code"
                        && attribute_name == b"class"
                        && begins_with(&attribute_value, b"language-")
                    {
                        argument = attribute_value.get(9..).unwrap_or_default().to_vec();
                    } else if tag_name == b"span"
                        && attribute_name == b"class"
                        && begins_with(&attribute_value, b"tg-")
                    {
                        argument = attribute_value.get(3..).unwrap_or_default().to_vec();
                    } else if tag_name == b"tg-emoji" && attribute_name == b"emoji-id" {
                        argument = attribute_value;
                    } else if tag_name == b"blockquote" && attribute_name == b"expandable" {
                        argument = b"1".to_vec();
                    } else if tag_name == b"tg-time" && attribute_name == b"unix" {
                        date = to_integer::<i32>(&attribute_value);
                    } else if tag_name == b"tg-time" && attribute_name == b"format" {
                        argument = attribute_value;
                    }
                }

                if tag_name == b"span" && argument != b"spoiler" {
                    return Err(Status::error(
                        400,
                        format!(
                            "Tag \"span\" must have class \"tg-spoiler\" at byte offset {begin_pos}"
                        ),
                    ));
                }

                nested_entities.push(EntityInfo {
                    tag_name,
                    argument,
                    date,
                    entity_offset: utf16_offset,
                    entity_begin_pos: result_size,
                });
            } else {
                if nested_entities.is_empty() {
                    return Err(Status::error(
                        400,
                        format!("Unexpected end tag at byte offset {begin_pos}"),
                    ));
                }

                while !is_space(c_str_at(text, i)) && c_str_at(text, i) != b'>' {
                    i = i.wrapping_add(1);
                }
                let end_tag_name =
                    to_lower_slice(text.get(begin_pos.wrapping_add(2)..i).unwrap_or_default());
                while is_space(c_str_at(text, i)) && c_str_at(text, i) != 0 {
                    i = i.wrapping_add(1);
                }
                if c_str_at(text, i) != b'>' {
                    return Err(Status::error(
                        400,
                        format!("Unclosed end tag at byte offset {begin_pos}"),
                    ));
                }

                let Some(back) = nested_entities.last_mut() else {
                    break 'body;
                };
                let tag_name = back.tag_name.as_slice();
                if !end_tag_name.is_empty() && end_tag_name != tag_name {
                    return Err(Status::error(
                        400,
                        [
                            format!("Unmatched end tag at byte offset {begin_pos}, expected \"</")
                                .as_bytes(),
                            tag_name,
                            b">\", found \"</",
                            &end_tag_name,
                            b">\"",
                        ]
                        .concat(),
                    ));
                }

                if utf16_offset > back.entity_offset {
                    let entity_offset = back.entity_offset;
                    let entity_length = utf16_offset.wrapping_sub(entity_offset);
                    if tag_name == b"i" || tag_name == b"em" {
                        entities.push(MessageEntity::new(
                            Type::Italic,
                            entity_offset,
                            entity_length,
                            Vec::new(),
                        ));
                    } else if tag_name == b"b" || tag_name == b"strong" {
                        entities.push(MessageEntity::new(
                            Type::Bold,
                            entity_offset,
                            entity_length,
                            Vec::new(),
                        ));
                    } else if tag_name == b"s" || tag_name == b"strike" || tag_name == b"del" {
                        entities.push(MessageEntity::new(
                            Type::Strikethrough,
                            entity_offset,
                            entity_length,
                            Vec::new(),
                        ));
                    } else if tag_name == b"u" || tag_name == b"ins" {
                        entities.push(MessageEntity::new(
                            Type::Underline,
                            entity_offset,
                            entity_length,
                            Vec::new(),
                        ));
                    } else if tag_name == b"tg-spoiler"
                        || (tag_name == b"span" && back.argument == b"spoiler")
                    {
                        entities.push(MessageEntity::new(
                            Type::Spoiler,
                            entity_offset,
                            entity_length,
                            Vec::new(),
                        ));
                    } else if tag_name == b"tg-emoji" {
                        let r_document_id = to_integer_safe::<i64>(&back.argument);
                        let document_id = match r_document_id {
                            Ok(document_id) if document_id != 0 => document_id,
                            _ => {
                                return Err(Status::error(
                                    400,
                                    "Invalid custom emoji identifier specified",
                                ));
                            }
                        };
                        entities.push(MessageEntity::with_custom_emoji_id(
                            Type::CustomEmoji,
                            entity_offset,
                            entity_length,
                            CustomEmojiId::new(document_id),
                        ));
                    } else if tag_name == b"tg-time" {
                        let formatted_date = FormattedDate::get_formatted_date_from_format(
                            back.date,
                            &back.argument,
                        )?;
                        if back.date > 0 {
                            entities.push(MessageEntity::with_date(
                                Type::FormattedDate,
                                entity_offset,
                                entity_length,
                                formatted_date,
                            ));
                        }
                    } else if tag_name == b"a" {
                        let mut url = mem::take(&mut back.argument);
                        if url.is_empty() {
                            // Each link that takes its text copies it here,
                            // and links nest without limit, so the work grows
                            // with their depth times the text's length,
                            // quadratic under the server's 32,768-byte cap.
                            url = text
                                .get(back.entity_begin_pos..result_size)
                                .unwrap_or_default()
                                .to_vec();
                        }
                        let user_id = get_link_user_id(&url);
                        if user_id.is_valid() {
                            entities.push(MessageEntity::with_user_id(
                                entity_offset,
                                entity_length,
                                user_id,
                            ));
                        } else {
                            url = get_checked_link(&url, false, false, recorder);
                            if !url.is_empty() {
                                entities.push(MessageEntity::new(
                                    Type::TextUrl,
                                    entity_offset,
                                    entity_length,
                                    url,
                                ));
                            }
                        }
                    } else if tag_name == b"pre" {
                        if let Some(last) = entities.last_mut().filter(|last| {
                            last.r#type == Type::Code
                                && last.offset == entity_offset
                                && last.length == entity_length
                                && !last.argument.is_empty()
                        }) {
                            last.r#type = Type::PreCode;
                        } else {
                            entities.push(MessageEntity::new(
                                Type::Pre,
                                entity_offset,
                                entity_length,
                                Vec::new(),
                            ));
                        }
                    } else if tag_name == b"code" {
                        if let Some(last) = entities.last_mut().filter(|last| {
                            last.r#type == Type::Pre
                                && last.offset == entity_offset
                                && last.length == entity_length
                                && !back.argument.is_empty()
                        }) {
                            last.r#type = Type::PreCode;
                            last.argument = mem::take(&mut back.argument);
                        } else {
                            entities.push(MessageEntity::new(
                                Type::Code,
                                entity_offset,
                                entity_length,
                                mem::take(&mut back.argument),
                            ));
                        }
                    } else if tag_name == b"blockquote" {
                        if !back.argument.is_empty() {
                            entities.push(MessageEntity::new(
                                Type::ExpandableBlockQuote,
                                entity_offset,
                                entity_length,
                                Vec::new(),
                            ));
                        } else {
                            entities.push(MessageEntity::new(
                                Type::BlockQuote,
                                entity_offset,
                                entity_length,
                                Vec::new(),
                            ));
                        }
                    }
                }
                nested_entities.pop();
            }
        }
        i = i.wrapping_add(1);
    }
    if let Some(back) = nested_entities.last() {
        return Err(Status::error(
            400,
            [
                b"Can't find end tag corresponding to start tag \"".as_slice(),
                &back.tag_name,
                b"\"",
            ]
            .concat(),
        ));
    }

    for entity in &mut entities {
        if entity.r#type == Type::Code && !entity.argument.is_empty() {
            entity.argument.clear();
        }
    }

    sort_entities(&mut entities, recorder);

    text.truncate(result_size);
    if need_recheck_utf8 && !check_utf8(text) {
        return Err(Status::error(
            400,
            "Text contains invalid Unicode characters after decoding HTML entities, check for \
             unmatched surrogate code units",
        ));
    }
    Ok(entities)
}

// Ported from td/telegram/MessageEntity.cpp,
// get_message_entities(const UserManager *user_manager,
//     vector<tl_object_ptr<td_api::textEntity>> &&input_entities).
fn get_message_entities(
    user_manager: Option<&UserManager>,
    input_entities: Vec<Option<td_api::TextEntity>>,
    allow_all: bool,
    recorder: &mut Recorder,
) -> Result<Vec<MessageEntity>> {
    let mut entities = Vec::with_capacity(input_entities.len());
    for input_entity in input_entities {
        let Some(td_api::TextEntity {
            offset,
            length,
            r#type: Some(r#type),
        }) = input_entity
        else {
            continue;
        };

        match r#type {
            TextEntityType::TextEntityTypeMention => {
                entities.push(MessageEntity::new(
                    Type::Mention,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeHashtag => {
                entities.push(MessageEntity::new(
                    Type::Hashtag,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeBotCommand => {
                entities.push(MessageEntity::new(
                    Type::BotCommand,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeUrl => {
                entities.push(MessageEntity::new(Type::Url, offset, length, Vec::new()));
            }
            TextEntityType::TextEntityTypeEmailAddress => {
                entities.push(MessageEntity::new(
                    Type::EmailAddress,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeCashtag => {
                entities.push(MessageEntity::new(
                    Type::Cashtag,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypePhoneNumber => {
                entities.push(MessageEntity::new(
                    Type::PhoneNumber,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeBankCardNumber => {
                entities.push(MessageEntity::new(
                    Type::BankCardNumber,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeBold => {
                entities.push(MessageEntity::new(Type::Bold, offset, length, Vec::new()));
            }
            TextEntityType::TextEntityTypeItalic => {
                entities.push(MessageEntity::new(Type::Italic, offset, length, Vec::new()));
            }
            TextEntityType::TextEntityTypeUnderline => {
                entities.push(MessageEntity::new(
                    Type::Underline,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeStrikethrough => {
                entities.push(MessageEntity::new(
                    Type::Strikethrough,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeBlockQuote => {
                entities.push(MessageEntity::new(
                    Type::BlockQuote,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeCode => {
                entities.push(MessageEntity::new(Type::Code, offset, length, Vec::new()));
            }
            TextEntityType::TextEntityTypePre => {
                entities.push(MessageEntity::new(Type::Pre, offset, length, Vec::new()));
            }
            TextEntityType::TextEntityTypePreCode { mut language } => {
                if !clean_input_string(&mut language) {
                    return Err(Status::error(
                        400,
                        "MessageEntityPreCode.language must be encoded in UTF-8",
                    ));
                }
                entities.push(MessageEntity::new(Type::PreCode, offset, length, language));
            }
            TextEntityType::TextEntityTypeTextUrl { mut url } => {
                if !clean_input_string(&mut url) {
                    return Err(Status::error(
                        400,
                        "MessageEntityTextUrl.url must be encoded in UTF-8",
                    ));
                }
                let user_id = get_link_user_id(&url);
                if user_id.is_valid() {
                    if let Some(user_manager) = user_manager {
                        user_manager.get_input_user(user_id)?;
                    }
                    entities.push(MessageEntity::with_user_id(offset, length, user_id));
                } else {
                    let url = match check_link(&url, false, false, recorder) {
                        Ok(url) => url,
                        Err(error) => {
                            return Err(Status::error(
                                400,
                                [b"Entity ".as_slice(), error.message()].concat(),
                            ));
                        }
                    };
                    entities.push(MessageEntity::new(Type::TextUrl, offset, length, url));
                }
            }
            TextEntityType::TextEntityTypeMentionName { user_id } => {
                let user_id = UserId::new(user_id);
                if let Some(user_manager) = user_manager {
                    user_manager.get_input_user(user_id)?;
                }
                entities.push(MessageEntity::with_user_id(offset, length, user_id));
            }
            TextEntityType::TextEntityTypeMediaTimestamp { media_timestamp } => {
                if media_timestamp < 0 {
                    return Err(Status::error(400, "Invalid media timestamp specified"));
                }
                entities.push(MessageEntity::with_media_timestamp(
                    Type::MediaTimestamp,
                    offset,
                    length,
                    media_timestamp,
                ));
            }
            TextEntityType::TextEntityTypeSpoiler => {
                entities.push(MessageEntity::new(
                    Type::Spoiler,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeCustomEmoji { custom_emoji_id } => {
                let custom_emoji_id = CustomEmojiId::new(custom_emoji_id);
                if !custom_emoji_id.is_valid() {
                    return Err(Status::error(
                        400,
                        "Invalid custom emoji identifier specified",
                    ));
                }
                entities.push(MessageEntity::with_custom_emoji_id(
                    Type::CustomEmoji,
                    offset,
                    length,
                    custom_emoji_id,
                ));
            }
            TextEntityType::TextEntityTypeExpandableBlockQuote => {
                entities.push(MessageEntity::new(
                    Type::ExpandableBlockQuote,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            TextEntityType::TextEntityTypeDateTime {
                unix_time,
                formatting_type,
            } => {
                let date = FormattedDate::get_formatted_date(unix_time, formatting_type.as_ref())?;
                entities.push(MessageEntity::with_date(
                    Type::FormattedDate,
                    offset,
                    length,
                    date,
                ));
            }
            TextEntityType::TextEntityTypeTonAddress => {
                entities.push(MessageEntity::new(
                    Type::TonAddress,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
        }
        if !allow_all
            && entities
                .last()
                .is_some_and(|entity| !is_user_entity(entity.r#type))
        {
            entities.pop();
        }
    }
    Ok(entities)
}

// Ported from td/telegram/MessageEntity.cpp,
// get_message_entities(const UserManager *user_manager,
//     vector<tl_object_ptr<telegram_api::MessageEntity>> &&server_entities).
fn get_message_entities_from_server(
    user_manager: Option<&UserManager>,
    server_entities: Vec<telegram_api::MessageEntity>,
    recorder: &mut Recorder,
) -> Vec<MessageEntity> {
    let mut entities = Vec::with_capacity(server_entities.len());
    for server_entity in server_entities {
        match server_entity {
            telegram_api::MessageEntity::MessageEntityUnknown { .. } => {}
            telegram_api::MessageEntity::MessageEntityMention { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::Mention,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityHashtag { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::Hashtag,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityCashtag { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::Cashtag,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityPhone { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::PhoneNumber,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityBotCommand { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::BotCommand,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityBankCard { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::BankCardNumber,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityUrl { offset, length } => {
                entities.push(MessageEntity::new(Type::Url, offset, length, Vec::new()));
            }
            telegram_api::MessageEntity::MessageEntityEmail { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::EmailAddress,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityBold { offset, length } => {
                entities.push(MessageEntity::new(Type::Bold, offset, length, Vec::new()));
            }
            telegram_api::MessageEntity::MessageEntityItalic { offset, length } => {
                entities.push(MessageEntity::new(Type::Italic, offset, length, Vec::new()));
            }
            telegram_api::MessageEntity::MessageEntityUnderline { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::Underline,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityStrike { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::Strikethrough,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntitySpoiler { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::Spoiler,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityBlockquote {
                collapsed,
                offset,
                length,
            } => {
                let r#type = if collapsed {
                    Type::ExpandableBlockQuote
                } else {
                    Type::BlockQuote
                };
                entities.push(MessageEntity::new(r#type, offset, length, Vec::new()));
            }
            telegram_api::MessageEntity::MessageEntityCode { offset, length } => {
                entities.push(MessageEntity::new(Type::Code, offset, length, Vec::new()));
            }
            telegram_api::MessageEntity::MessageEntityPre {
                offset,
                length,
                language,
            } => {
                if language.is_empty() {
                    entities.push(MessageEntity::new(Type::Pre, offset, length, Vec::new()));
                } else {
                    entities.push(MessageEntity::new(Type::PreCode, offset, length, language));
                }
            }
            telegram_api::MessageEntity::MessageEntityTextUrl {
                offset,
                length,
                url,
            } => {
                let r_url = check_link(&url, false, false, recorder);
                let Ok(url) = r_url else {
                    continue;
                };
                entities.push(MessageEntity::new(Type::TextUrl, offset, length, url));
            }
            telegram_api::MessageEntity::MessageEntityMentionName {
                offset,
                length,
                user_id,
            } => {
                let user_id = UserId::new(user_id);
                if !user_id.is_valid() {
                    continue;
                }
                let Some(user_manager) = user_manager else {
                    continue;
                };
                if !user_manager.have_min_user(user_id) {
                    continue;
                }
                entities.push(MessageEntity::with_user_id(offset, length, user_id));
            }
            telegram_api::MessageEntity::MessageEntityCustomEmoji {
                offset,
                length,
                document_id,
            } => {
                entities.push(MessageEntity::with_custom_emoji_id(
                    Type::CustomEmoji,
                    offset,
                    length,
                    CustomEmojiId::new(document_id),
                ));
            }
            telegram_api::MessageEntity::MessageEntityFormattedDate {
                relative,
                short_time,
                long_time,
                short_date,
                long_date,
                day_of_week,
                offset,
                length,
                date,
            } => {
                let date = FormattedDate::with_formats(
                    date,
                    relative,
                    short_time,
                    long_time,
                    short_date,
                    long_date,
                    day_of_week,
                );
                if !date.is_valid() {
                    continue;
                }
                entities.push(MessageEntity::with_date(
                    Type::FormattedDate,
                    offset,
                    length,
                    date,
                ));
            }
            telegram_api::MessageEntity::MessageEntityTonAddress { offset, length } => {
                entities.push(MessageEntity::new(
                    Type::TonAddress,
                    offset,
                    length,
                    Vec::new(),
                ));
            }
            telegram_api::MessageEntity::MessageEntityDiffInsert { .. }
            | telegram_api::MessageEntity::MessageEntityDiffReplace { .. }
            | telegram_api::MessageEntity::MessageEntityDiffDelete { .. } => {}
            telegram_api::MessageEntity::InputMessageEntityMentionName { .. } => {}
        }
    }
    entities
}

// Ported from td/telegram/MessageEntity.cpp,
// clean_input_string_with_entities().
//
// The entities are sorted and may nest, but never intersect.
fn clean_input_string_with_entities(
    text: &[u8],
    entities: &mut [MessageEntity],
) -> Result<Vec<u8>> {
    struct EntityInfo {
        entity: usize,
        utf16_skipped_before: i32,
    }
    let mut nested_entities_stack: Vec<EntityInfo> = Vec::new();
    let mut current_entity: usize = 0;

    let mut utf16_offset: i32 = 0;
    let mut utf16_skipped: i32 = 0;

    let text_size = text.len();

    let mut result: Vec<u8> = Vec::with_capacity(text_size);
    let mut pos: usize = 0;
    while pos <= text_size {
        let c = c_str_at(text, pos);
        let is_utf8_character_begin = is_utf8_character_first_code_unit(c);
        if is_utf8_character_begin {
            while let Some(&EntityInfo {
                entity: index,
                utf16_skipped_before,
            }) = nested_entities_stack.last()
            {
                let Some(entity) = entities.get_mut(index) else {
                    break;
                };
                let entity_end = entity.offset.wrapping_add(entity.length);
                if utf16_offset < entity_end {
                    break;
                }

                if utf16_offset != entity_end {
                    return Err(Status::error(
                        400,
                        format!(
                            "Entity beginning at UTF-16 offset {} ends in a middle of a UTF-16 \
                             symbol at byte offset {pos}",
                            entity.offset
                        ),
                    ));
                }

                let skipped_before_current_entity = utf16_skipped_before;
                entity.offset = entity.offset.wrapping_sub(skipped_before_current_entity);
                entity.length = entity
                    .length
                    .wrapping_sub(utf16_skipped.wrapping_sub(skipped_before_current_entity));
                nested_entities_stack.pop();
            }
            while let Some(entity) = entities.get(current_entity) {
                if utf16_offset < entity.offset {
                    break;
                }
                if utf16_offset != entity.offset {
                    return Err(Status::error(
                        400,
                        format!(
                            "Entity begins in a middle of a UTF-16 symbol at byte offset {pos}"
                        ),
                    ));
                }
                nested_entities_stack.push(EntityInfo {
                    entity: current_entity,
                    utf16_skipped_before: utf16_skipped,
                });
                current_entity = current_entity.wrapping_add(1);
            }
        }
        if pos == text_size {
            break;
        }

        match c {
            0..=9 | 11 | 12 | 14..=32 => {
                result.push(b' ');
                utf16_offset = utf16_offset.wrapping_add(1);
            }
            b'\r' => {
                utf16_offset = utf16_offset.wrapping_add(1);
                utf16_skipped = utf16_skipped.wrapping_add(1);
            }
            _ => 'default: {
                if is_utf8_character_begin {
                    // A character of four bytes takes a surrogate pair.
                    utf16_offset = utf16_offset
                        .wrapping_add(1)
                        .wrapping_add(i32::from(c >= 0xf0));
                }
                if c == 0xe2 && pos.wrapping_add(2) < text_size {
                    let mut next = c_str_at(text, pos.wrapping_add(1));
                    if next == 0x80 {
                        next = c_str_at(text, pos.wrapping_add(2));
                        if (0xa8..=0xae).contains(&next) {
                            pos = pos.wrapping_add(2);
                            utf16_skipped = utf16_skipped.wrapping_add(1);
                            break 'default;
                        }
                    }
                }
                if c == 0xcc && pos.wrapping_add(1) < text_size {
                    let next = c_str_at(text, pos.wrapping_add(1));
                    if next == 0xb3 || next == 0xbf || next == 0x8a {
                        pos = pos.wrapping_add(1);
                        utf16_skipped = utf16_skipped.wrapping_add(1);
                        break 'default;
                    }
                }

                result.push(c);
            }
        }
        pos = pos.wrapping_add(1);
    }

    if let Some(entity) = entities.get(current_entity) {
        return Err(Status::error(
            400,
            format!(
                "Entity begins after the end of the text at UTF-16 offset {}",
                entity.offset
            ),
        ));
    }
    if let Some(&EntityInfo { entity: index, .. }) = nested_entities_stack.last() {
        if let Some(entity) = entities.get(index) {
            return Err(Status::error(
                400,
                format!(
                    "Entity beginning at UTF-16 offset {} ends after the end of the text at \
                     UTF-16 offset {}",
                    entity.offset,
                    entity.offset.wrapping_add(entity.length)
                ),
            ));
        }
    }

    replace_offending_characters(&mut result);
    Ok(result)
}

// Ported from td/telegram/MessageEntity.cpp, remove_invalid_entities().
//
// Removes the empty entities, which are sorted by offset and length, but not
// always by type. Returns the position of the text's last byte that is no space
// or line feed, and that byte's UTF-16 offset, which a call without entities
// leaves 0; a text without such a byte gives its length and -1.
fn remove_invalid_entities(text: &[u8], entities: &mut Vec<MessageEntity>) -> (usize, i32) {
    if entities.is_empty() {
        // Without entities, the caller reads the offset only to tell -1 apart,
        // so the fast path leaves it 0.
        for (back_pos, &c) in text.iter().enumerate().rev() {
            if c != b'\n' && c != b' ' {
                return (back_pos, 0);
            }
        }

        return (text.len(), -1);
    }

    let mut last_non_whitespace_pos = text.len();

    let mut utf16_offset: i32 = 0;
    let mut last_non_whitespace_utf16_offset: i32 = -1;

    remove_empty_entities(entities);

    let mut pos: usize = 0;
    while pos < text.len() {
        let c = c_str_at(text, pos);
        match c {
            b'\n' | b' ' => {}
            _ => {
                while !is_utf8_character_first_code_unit(c_str_at(text, pos.wrapping_add(1))) {
                    pos = pos.wrapping_add(1);
                }
                // A character of four bytes takes a surrogate pair.
                utf16_offset = utf16_offset.wrapping_add(i32::from(c >= 0xf0));
                last_non_whitespace_pos = pos;
                last_non_whitespace_utf16_offset = utf16_offset;
            }
        }

        utf16_offset = utf16_offset.wrapping_add(1);
        pos = pos.wrapping_add(1);
    }
    (last_non_whitespace_pos, last_non_whitespace_utf16_offset)
}

// Ported from td/telegram/MessageEntity.cpp, split_entities().
//
// The entities are splittable ones alone.
fn split_entities(
    entities: &mut Vec<MessageEntity>,
    other_entities: &[MessageEntity],
    recorder: &mut Recorder,
) {
    // Upstream's lambdas share this state, and each is one of its methods.
    struct Splitter<'a> {
        entities: &'a [MessageEntity],
        begin_pos: [i32; SPLITTABLE_ENTITY_TYPE_COUNT],
        end_pos: [i32; SPLITTABLE_ENTITY_TYPE_COUNT],
        it: usize,
        result: Vec<MessageEntity>,
        nested_entities_stack: Vec<&'a MessageEntity>,
    }

    fn set(positions: &mut [i32], index: usize, value: i32) {
        if let Some(position) = positions.get_mut(index) {
            *position = value;
        }
    }

    impl Splitter<'_> {
        fn flush_entities(&mut self, offset: i32) {
            for r#type in [
                Type::Bold,
                Type::Italic,
                Type::Underline,
                Type::Strikethrough,
                Type::Spoiler,
            ] {
                let index = get_splittable_entity_type_index(r#type);
                let (Some(&begin_pos), Some(&end_pos)) =
                    (self.begin_pos.get(index), self.end_pos.get(index))
                else {
                    continue;
                };
                if end_pos != 0 && begin_pos < offset {
                    if end_pos <= offset {
                        self.result.push(MessageEntity::new(
                            r#type,
                            begin_pos,
                            end_pos.wrapping_sub(begin_pos),
                            Vec::new(),
                        ));
                        set(&mut self.begin_pos, index, 0);
                        set(&mut self.end_pos, index, 0);
                    } else {
                        self.result.push(MessageEntity::new(
                            r#type,
                            begin_pos,
                            offset.wrapping_sub(begin_pos),
                            Vec::new(),
                        ));
                        set(&mut self.begin_pos, index, offset);
                    }
                }
            }
        }

        fn add_entities(&mut self, end_offset: i32) {
            let entities = self.entities;
            while let Some(entity) = entities.get(self.it) {
                if entity.offset >= end_offset {
                    break;
                }
                let index = get_splittable_entity_type_index(entity.r#type);
                let end_pos = self.end_pos.get(index).copied().unwrap_or(0);
                if entity.offset <= end_pos && end_pos != 0 {
                    if entity.offset.wrapping_add(entity.length) > end_pos {
                        set(
                            &mut self.end_pos,
                            index,
                            entity.offset.wrapping_add(entity.length),
                        );
                    }
                } else {
                    self.flush_entities(entity.offset);
                    set(&mut self.begin_pos, index, entity.offset);
                    set(
                        &mut self.end_pos,
                        index,
                        entity.offset.wrapping_add(entity.length),
                    );
                }
                self.it = self.it.wrapping_add(1);
            }
            self.flush_entities(end_offset);
        }

        fn add_offset(&mut self, offset: i32) {
            while let Some(&back) = self.nested_entities_stack.last() {
                let back_end = back.offset.wrapping_add(back.length);
                if offset < back_end {
                    break;
                }
                let old_size = self.result.len();
                self.add_entities(back_end);
                // A pre entity keeps no splittable entity inside it.
                if is_pre_entity(back.r#type) {
                    self.result.truncate(old_size);
                }
                self.nested_entities_stack.pop();
            }

            self.add_entities(offset);
        }
    }

    let result = {
        let mut splitter = Splitter {
            entities: entities.as_slice(),
            begin_pos: [0; SPLITTABLE_ENTITY_TYPE_COUNT],
            end_pos: [0; SPLITTABLE_ENTITY_TYPE_COUNT],
            it: 0,
            result: Vec::new(),
            nested_entities_stack: Vec::new(),
        };
        for other_entity in other_entities {
            splitter.add_offset(other_entity.offset);
            splitter.nested_entities_stack.push(other_entity);
        }
        splitter.add_offset(i32::MAX);
        splitter.result
    };

    *entities = result;

    // The entities are sorted by offset alone now, so they sort again where
    // needed.
    sort_entities(entities, recorder);
}

// Ported from td/telegram/MessageEntity.cpp, resplit_entities().
//
// Each fix resplits once, so as not to merge some adjacent entities.
fn resplit_entities(
    mut splittable_entities: Vec<MessageEntity>,
    mut entities: Vec<MessageEntity>,
    recorder: &mut Recorder,
) -> Vec<MessageEntity> {
    if !splittable_entities.is_empty() {
        split_entities(&mut splittable_entities, &entities, recorder); // can merge some entities

        if entities.is_empty() {
            return splittable_entities;
        }

        combine(&mut entities, splittable_entities);
        sort_entities(&mut entities, recorder);
    }
    entities
}

// Ported from td/telegram/MessageEntity.cpp, fix_entities().
fn fix_entities(entities: &mut Vec<MessageEntity>, recorder: &mut Recorder) {
    sort_entities(entities, recorder);

    if are_entities_valid(entities) {
        return;
    }

    let mut continuous_entities = Vec::new();
    let mut blockquote_entities = Vec::new();
    let mut splittable_entities = Vec::new();
    for entity in mem::take(entities) {
        if is_splittable_entity(entity.r#type) {
            splittable_entities.push(entity);
        } else if is_blockquote_entity(entity.r#type) {
            blockquote_entities.push(entity);
        } else {
            continuous_entities.push(entity);
        }
    }
    remove_intersecting_entities(&mut continuous_entities);

    if !blockquote_entities.is_empty() {
        remove_intersecting_entities(&mut blockquote_entities);

        remove_entities_intersecting_blockquote(&mut continuous_entities, &blockquote_entities);

        combine(&mut continuous_entities, blockquote_entities);
        sort_entities(&mut continuous_entities, recorder);
    }

    *entities = resplit_entities(splittable_entities, continuous_entities, recorder);
}

// Ported from td/telegram/MessageEntity.cpp, merge_new_entities().
fn merge_new_entities(
    entities: &mut Vec<MessageEntity>,
    mut new_entities: Vec<MessageEntity>,
    recorder: &mut Recorder,
) {
    if new_entities.is_empty() {
        return;
    }

    let mut continuous_entities = Vec::new();
    let mut blockquote_entities = Vec::new();
    let mut splittable_entities = Vec::new();
    for entity in mem::take(entities) {
        if is_splittable_entity(entity.r#type) {
            splittable_entities.push(entity);
        } else if is_blockquote_entity(entity.r#type) {
            blockquote_entities.push(entity);
        } else {
            continuous_entities.push(entity);
        }
    }

    remove_entities_intersecting_blockquote(&mut new_entities, &blockquote_entities);

    // The merge comes before the blockquote entities join, which would drop each
    // new entity inside them.
    continuous_entities = merge_entities(continuous_entities, new_entities);

    if !blockquote_entities.is_empty() {
        combine(&mut continuous_entities, blockquote_entities);
        sort_entities(&mut continuous_entities, recorder);
    }

    *entities = resplit_entities(splittable_entities, continuous_entities, recorder);
}

// Ported from td/telegram/MessageEntity.cpp, fix_formatted_text().
#[expect(
    clippy::too_many_arguments,
    reason = "upstream's signature, which the port keeps"
)]
pub(crate) fn fix_formatted_text(
    text: &mut Vec<u8>,
    entities: &mut Vec<MessageEntity>,
    allow_empty: bool,
    allow_empty_string: bool,
    skip_new_entities: bool,
    skip_bot_commands: bool,
    skip_media_timestamps: bool,
    skip_trim: bool,
    mut ltrim_count: Option<&mut i32>,
    recorder: &mut Recorder,
) -> Result<()> {
    let mut result: Vec<u8>;
    if entities.is_empty() {
        // The fast path cleans the text alone.
        if !clean_input_string(text) {
            return Err(Status::error(400, "Strings must be encoded in UTF-8"));
        }
        result = mem::take(text);
    } else {
        if !check_utf8(text) {
            return Err(Status::error(400, "Strings must be encoded in UTF-8"));
        }

        for entity in entities.iter() {
            if entity.offset < 0 || entity.offset > 1_000_000 {
                return Err(Status::error(
                    400,
                    format!("Receive an entity with incorrect offset {}", entity.offset),
                ));
            }
            if entity.length < 0 || entity.length > 1_000_000 {
                return Err(Status::error(
                    400,
                    format!("Receive an entity with incorrect length {}", entity.length),
                ));
            }
        }
        remove_empty_entities(entities);

        fix_entities(entities, recorder);

        result = clean_input_string_with_entities(text, entities)?;
    }

    // The entities are still sorted by offset and length, but not by type,
    // since a removed character can leave several entities ending together.

    let (last_non_whitespace_pos, last_non_whitespace_utf16_offset) =
        remove_invalid_entities(&result, entities);
    if last_non_whitespace_utf16_offset == -1 {
        if allow_empty {
            text.clear();
            entities.clear();
            return Ok(());
        }
        return Err(Status::error(400, "Text must be non-empty"));
    }

    // The removed characters can leave splittable entities that need
    // concatenating, so the entities are fixed again.
    fix_entities(entities, recorder);

    if let Some(count) = ltrim_count.as_deref_mut() {
        *count = 0;
    }
    if skip_trim {
        *text = result;
    } else {
        result.truncate(last_non_whitespace_pos.wrapping_add(1));
        while entities
            .last()
            .is_some_and(|entity| entity.offset > last_non_whitespace_utf16_offset)
        {
            entities.pop();
        }
        let mut need_sort = false;
        for entity in entities.iter_mut() {
            if entity.offset.wrapping_add(entity.length)
                > last_non_whitespace_utf16_offset.wrapping_add(1)
            {
                entity.length = last_non_whitespace_utf16_offset
                    .wrapping_add(1)
                    .wrapping_sub(entity.offset);
                need_sort = true;
            }
        }
        if need_sort {
            sort_entities(entities, recorder);
        }

        let mut first_non_whitespaces_pos: usize = 0;
        // The offsets are never negative here.
        let first_entity_begin_pos = entities.first().map_or(result.len(), |entity| {
            usize::try_from(entity.offset).unwrap_or(usize::MAX)
        });
        while first_non_whitespaces_pos < first_entity_begin_pos
            && (c_str_at(&result, first_non_whitespaces_pos) == b' '
                || c_str_at(&result, first_non_whitespaces_pos) == b'\n')
        {
            first_non_whitespaces_pos = first_non_whitespaces_pos.wrapping_add(1);
        }
        if first_non_whitespaces_pos > 0 {
            let offset = i32::try_from(first_non_whitespaces_pos).unwrap_or(i32::MAX);
            if let Some(count) = ltrim_count {
                *count = offset;
            }
            *text = result
                .get(first_non_whitespaces_pos..)
                .unwrap_or_default()
                .to_vec();
            for entity in entities.iter_mut() {
                entity.offset = entity.offset.wrapping_sub(offset);
            }
        } else {
            *text = result;
        }
    }

    if is_empty_string(text) {
        if !allow_empty {
            return Err(Status::error(400, "Text must be non-empty"));
        }
        if !allow_empty_string {
            text.clear();
            entities.clear();
        }
    }

    const LENGTH_LIMIT: usize = 35000;
    if text.len() > LENGTH_LIMIT {
        let mut new_size = LENGTH_LIMIT;
        while !is_utf8_character_first_code_unit(c_str_at(text, new_size)) {
            new_size = new_size.wrapping_sub(1);
        }
        text.truncate(new_size);

        let text_utf16_length = text_length(text);
        remove_if(entities, |entity| {
            entity.offset.wrapping_add(entity.length) > text_utf16_length
        });
    }

    if !skip_new_entities {
        merge_new_entities(
            entities,
            find_entities(text, skip_bot_commands, skip_media_timestamps),
            recorder,
        );
    } else if !skip_media_timestamps {
        merge_new_entities(entities, find_media_timestamp_entities(text), recorder);
    }

    Ok(())
}

// Ported from td/telegram/MessageEntity.cpp, get_message_text().
pub(crate) fn get_message_text(
    user_manager: Option<&UserManager>,
    mut message_text: Vec<u8>,
    server_entities: Vec<telegram_api::MessageEntity>,
    skip_new_entities: bool,
    skip_media_timestamps: bool,
    recorder: &mut Recorder,
) -> FormattedText {
    let mut entities = get_message_entities_from_server(user_manager, server_entities, recorder);
    let status = fix_formatted_text(
        &mut message_text,
        &mut entities,
        true,
        false,
        skip_new_entities,
        true,
        skip_media_timestamps,
        false,
        None,
        recorder,
    );
    if status.is_err() {
        if !clean_input_string(&mut message_text) {
            message_text.clear();
        }
        entities = find_entities(&message_text, false, skip_media_timestamps);
    }
    FormattedText {
        text: message_text,
        entities,
    }
}

// Ported from td/telegram/MessageEntity.cpp,
// get_formatted_text(const Td *td, DialogId dialog_id,
//     td_api::object_ptr<td_api::formattedText> &&text), for a bot.
pub(crate) fn get_formatted_text(
    td: &Td,
    dialog_id: DialogId,
    text: Option<td_api::FormattedText>,
    allow_empty: bool,
    skip_trim: bool,
    ltrim_count: Option<&mut i32>,
    recorder: &mut Recorder,
) -> Result<FormattedText> {
    let Some(mut text) = text else {
        if allow_empty {
            return Ok(FormattedText::default());
        }

        return Err(Status::error(400, "Text must be non-empty"));
    };

    let mut entities = get_message_entities(
        Some(&td.user_manager),
        mem::take(&mut text.entities),
        false,
        recorder,
    )?;
    let need_skip_bot_commands = need_always_skip_bot_commands(dialog_id);
    let parse_markdown = td
        .option_manager
        .get_option_boolean("always_parse_markdown", false);
    let skip_new_entities = td.option_manager.get_option_integer("session_count", 0) > 1;
    // For a bot, upstream allows an empty string where it allows an empty
    // text, and skips media timestamps whatever its caller asks.
    fix_formatted_text(
        &mut text.text,
        &mut entities,
        allow_empty,
        allow_empty,
        skip_new_entities || parse_markdown,
        skip_new_entities || need_skip_bot_commands,
        true,
        skip_trim,
        ltrim_count,
        recorder,
    )?;

    // The server never sets always_parse_markdown, which would parse the text
    // again here, and remove_unallowed_entities() removes nothing for a bot
    // (td/telegram/DialogManager.cpp,
    //     DialogManager::can_use_premium_custom_emoji_in_dialog()).
    Ok(FormattedText {
        text: text.text,
        entities,
    })
}

// Ported from td/telegram/MessageEntity.cpp, need_always_skip_bot_commands(),
// for a bot.
fn need_always_skip_bot_commands(dialog_id: DialogId) -> bool {
    !dialog_id.is_valid()
}

// Ported from td/telegram/MessageEntity.cpp,
// get_input_message_entities(const UserManager *user_manager,
//     const vector<MessageEntity> &entities).
pub(crate) fn get_input_message_entities(
    user_manager: &UserManager,
    entities: &[MessageEntity],
    recorder: &mut Recorder,
) -> Vec<telegram_api::MessageEntity> {
    let mut result = Vec::new();
    let mut splittable_entities = Vec::new();
    const MAX_USER_ENTITY_COUNT: usize = 100;
    let mut user_entity_count: usize = 0;
    for entity in entities {
        if !is_user_entity(entity.r#type) {
            continue;
        }
        if is_splittable_entity(entity.r#type) {
            splittable_entities.push(entity.clone());
            continue;
        }
        if entity.r#type == Type::CustomEmoji {
            result.push(telegram_api::MessageEntity::MessageEntityCustomEmoji {
                offset: entity.offset,
                length: entity.length,
                document_id: entity.custom_emoji_id.get(),
            });
            continue;
        }
        if user_entity_count >= MAX_USER_ENTITY_COUNT {
            continue;
        }
        user_entity_count = user_entity_count.wrapping_add(1);
        match entity.r#type {
            Type::BlockQuote => {
                result.push(telegram_api::MessageEntity::MessageEntityBlockquote {
                    collapsed: false,
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::Code => {
                result.push(telegram_api::MessageEntity::MessageEntityCode {
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::Pre => {
                result.push(telegram_api::MessageEntity::MessageEntityPre {
                    offset: entity.offset,
                    length: entity.length,
                    language: Vec::new(),
                });
            }
            Type::PreCode => {
                result.push(telegram_api::MessageEntity::MessageEntityPre {
                    offset: entity.offset,
                    length: entity.length,
                    language: entity.argument.clone(),
                });
            }
            Type::TextUrl => {
                result.push(telegram_api::MessageEntity::MessageEntityTextUrl {
                    offset: entity.offset,
                    length: entity.length,
                    url: entity.argument.clone(),
                });
            }
            Type::MentionName => {
                let input_user = user_manager.get_input_user_force(entity.user_id);
                result.push(telegram_api::MessageEntity::InputMessageEntityMentionName {
                    offset: entity.offset,
                    length: entity.length,
                    user_id: input_user,
                });
            }
            Type::ExpandableBlockQuote => {
                result.push(telegram_api::MessageEntity::MessageEntityBlockquote {
                    collapsed: true,
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::FormattedDate => {
                result.push(
                    entity
                        .date
                        .get_input_message_entity_formatted_date(entity.offset, entity.length),
                );
            }
            Type::Mention
            | Type::Hashtag
            | Type::BotCommand
            | Type::Url
            | Type::EmailAddress
            | Type::Bold
            | Type::Italic
            | Type::Cashtag
            | Type::PhoneNumber
            | Type::Underline
            | Type::Strikethrough
            | Type::BankCardNumber
            | Type::MediaTimestamp
            | Type::Spoiler
            | Type::CustomEmoji
            | Type::TonAddress
            | Type::Size => {}
        }
    }
    split_entities(&mut splittable_entities, &[], recorder);
    for entity in &splittable_entities {
        if user_entity_count >= MAX_USER_ENTITY_COUNT {
            break;
        }
        user_entity_count = user_entity_count.wrapping_add(1);

        match entity.r#type {
            Type::Bold => {
                result.push(telegram_api::MessageEntity::MessageEntityBold {
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::Italic => {
                result.push(telegram_api::MessageEntity::MessageEntityItalic {
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::Underline => {
                result.push(telegram_api::MessageEntity::MessageEntityUnderline {
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::Strikethrough => {
                result.push(telegram_api::MessageEntity::MessageEntityStrike {
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::Spoiler => {
                result.push(telegram_api::MessageEntity::MessageEntitySpoiler {
                    offset: entity.offset,
                    length: entity.length,
                });
            }
            Type::Mention
            | Type::Hashtag
            | Type::BotCommand
            | Type::Url
            | Type::EmailAddress
            | Type::Code
            | Type::Pre
            | Type::PreCode
            | Type::TextUrl
            | Type::MentionName
            | Type::Cashtag
            | Type::PhoneNumber
            | Type::BlockQuote
            | Type::BankCardNumber
            | Type::MediaTimestamp
            | Type::CustomEmoji
            | Type::ExpandableBlockQuote
            | Type::FormattedDate
            | Type::TonAddress
            | Type::Size => {}
        }
    }

    result
}

#[cfg(test)]
mod tests;
