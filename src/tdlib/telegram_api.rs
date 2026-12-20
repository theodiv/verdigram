// Ported from td/generate/scheme/telegram_api.tl of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/generate/scheme/telegram_api.tl, InputUser, without
// inputUserEmpty and inputUserFromMessage, which no path builds.
#[derive(Debug, PartialEq)]
pub(crate) enum InputUser {
    InputUserSelf,
    InputUser { user_id: i64, access_hash: i64 },
}

// Ported from td/generate/scheme/telegram_api.tl, MessageEntity, without the
// flags fields, which only serialization reads.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
#[derive(Debug, PartialEq)]
pub(crate) enum MessageEntity {
    MessageEntityUnknown {
        offset: i32,
        length: i32,
    },
    MessageEntityMention {
        offset: i32,
        length: i32,
    },
    MessageEntityHashtag {
        offset: i32,
        length: i32,
    },
    MessageEntityBotCommand {
        offset: i32,
        length: i32,
    },
    MessageEntityUrl {
        offset: i32,
        length: i32,
    },
    MessageEntityEmail {
        offset: i32,
        length: i32,
    },
    MessageEntityBold {
        offset: i32,
        length: i32,
    },
    MessageEntityItalic {
        offset: i32,
        length: i32,
    },
    MessageEntityCode {
        offset: i32,
        length: i32,
    },
    MessageEntityPre {
        offset: i32,
        length: i32,
        language: Vec<u8>,
    },
    MessageEntityTextUrl {
        offset: i32,
        length: i32,
        url: Vec<u8>,
    },
    MessageEntityMentionName {
        offset: i32,
        length: i32,
        user_id: i64,
    },
    InputMessageEntityMentionName {
        offset: i32,
        length: i32,
        user_id: InputUser,
    },
    MessageEntityPhone {
        offset: i32,
        length: i32,
    },
    MessageEntityCashtag {
        offset: i32,
        length: i32,
    },
    MessageEntityUnderline {
        offset: i32,
        length: i32,
    },
    MessageEntityStrike {
        offset: i32,
        length: i32,
    },
    MessageEntityBankCard {
        offset: i32,
        length: i32,
    },
    MessageEntitySpoiler {
        offset: i32,
        length: i32,
    },
    MessageEntityCustomEmoji {
        offset: i32,
        length: i32,
        document_id: i64,
    },
    MessageEntityBlockquote {
        collapsed: bool,
        offset: i32,
        length: i32,
    },
    MessageEntityFormattedDate {
        relative: bool,
        short_time: bool,
        long_time: bool,
        short_date: bool,
        long_date: bool,
        day_of_week: bool,
        offset: i32,
        length: i32,
        date: i32,
    },
    MessageEntityDiffInsert {
        offset: i32,
        length: i32,
    },
    MessageEntityDiffReplace {
        offset: i32,
        length: i32,
        old_text: Vec<u8>,
    },
    MessageEntityDiffDelete {
        offset: i32,
        length: i32,
    },
    MessageEntityTonAddress {
        offset: i32,
        length: i32,
    },
}
