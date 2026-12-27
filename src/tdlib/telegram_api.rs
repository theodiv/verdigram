// Ported from td/generate/scheme/telegram_api.tl of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/generate/scheme/telegram_api.tl, InputUser, without
// inputUserEmpty and inputUserFromMessage.
#[derive(Debug, PartialEq)]
pub(crate) enum InputUser {
    InputUserSelf,
    InputUser { user_id: i64, access_hash: i64 },
}

// Ported from td/generate/scheme/telegram_api.tl, Message, with message alone,
// without its fields but message, media, and entities.
#[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
pub(crate) enum Message {
    Message {
        message: Vec<u8>,
        media: Option<MessageMedia>,
        entities: Vec<MessageEntity>,
    },
}

// Ported from td/generate/scheme/telegram_api.tl, MessageMedia, with
// messageMediaPhoto, messageMediaDocument, messageMediaPaidMedia, and
// messageMediaWidget alone, each without its fields but document.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
pub(crate) enum MessageMedia {
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    MessageMediaPhoto,
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    MessageMediaDocument { document: Document },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    MessageMediaPaidMedia,
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    MessageMediaWidget,
}

// Ported from td/generate/scheme/telegram_api.tl, Document, with document
// alone, without its fields but attributes.
pub(crate) enum Document {
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    Document { attributes: Vec<DocumentAttribute> },
}

// Ported from td/generate/scheme/telegram_api.tl, DocumentAttribute, with
// documentAttributeAnimated, documentAttributeVideo, and
// documentAttributeAudio alone, each without its fields but voice.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
pub(crate) enum DocumentAttribute {
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    DocumentAttributeAnimated,
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    DocumentAttributeVideo,
    #[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
    DocumentAttributeAudio { voice: bool },
}

// Ported from td/generate/scheme/telegram_api.tl, MessageEntity, without the
// flags fields.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
#[derive(Debug, PartialEq)]
pub(crate) enum MessageEntity {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityUnknown {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityMention {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityHashtag {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityBotCommand {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityUrl {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityPhone {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityDiffInsert {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityDiffReplace {
        offset: i32,
        length: i32,
        old_text: Vec<u8>,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityDiffDelete {
        offset: i32,
        length: i32,
    },
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only Telegram's servers send it")
    )]
    MessageEntityTonAddress {
        offset: i32,
        length: i32,
    },
}

// Ported from td/generate/scheme/telegram_api.tl, EphemeralMessage, without
// its fields but message, entities, and media.
#[cfg_attr(not(test), expect(dead_code, reason = "no check's echo builds it"))]
pub(crate) enum EphemeralMessage {
    EphemeralMessage {
        message: Vec<u8>,
        entities: Vec<MessageEntity>,
        media: Option<MessageMedia>,
    },
}
