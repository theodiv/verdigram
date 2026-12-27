// Ported from td/generate/scheme/td_api.tl of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/generate/scheme/td_api.tl, error.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct Error {
    pub(crate) code: i32,
    pub(crate) message: Vec<u8>,
}

// Ported from td/generate/scheme/td_api.tl, textEntity.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct TextEntity {
    pub(crate) offset: i32,
    pub(crate) length: i32,
    pub(crate) r#type: Option<TextEntityType>,
}

// Ported from td/generate/scheme/td_api.tl, formattedText.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct FormattedText {
    pub(crate) text: Vec<u8>,
    pub(crate) entities: Vec<Option<TextEntity>>,
}

// Ported from td/generate/scheme/td_api.tl, message, with its content alone.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct Message {
    pub(crate) content: Option<MessageContent>,
}

// Ported from td/generate/scheme/td_api.tl, MessageContent, with messageText,
// without its link preview and its options, and each captioned media with its
// caption alone.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum MessageContent {
    MessageText { text: Option<FormattedText> },
    MessageAnimation { caption: Option<FormattedText> },
    MessageAudio { caption: Option<FormattedText> },
    MessageDocument { caption: Option<FormattedText> },
    MessagePaidMedia { caption: Option<FormattedText> },
    MessagePhoto { caption: Option<FormattedText> },
    MessageVideo { caption: Option<FormattedText> },
    MessageVoiceNote { caption: Option<FormattedText> },
    MessageWidget { caption: Option<FormattedText> },
}

// Ported from td/generate/scheme/td_api.tl, DateTimePartPrecision.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum DateTimePartPrecision {
    DateTimePartPrecisionNone,
    DateTimePartPrecisionShort,
    DateTimePartPrecisionLong,
}

// Ported from td/generate/scheme/td_api.tl, DateTimeFormattingType.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum DateTimeFormattingType {
    DateTimeFormattingTypeRelative,
    DateTimeFormattingTypeAbsolute {
        time_precision: Option<DateTimePartPrecision>,
        date_precision: Option<DateTimePartPrecision>,
        show_day_of_week: bool,
    },
}

// Ported from td/generate/scheme/td_api.tl, TextEntityType.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum TextEntityType {
    TextEntityTypeMention,
    TextEntityTypeHashtag,
    TextEntityTypeCashtag,
    TextEntityTypeBotCommand,
    TextEntityTypeUrl,
    TextEntityTypeEmailAddress,
    TextEntityTypePhoneNumber,
    TextEntityTypeBankCardNumber,
    TextEntityTypeTonAddress,
    TextEntityTypeBold,
    TextEntityTypeItalic,
    TextEntityTypeUnderline,
    TextEntityTypeStrikethrough,
    TextEntityTypeSpoiler,
    TextEntityTypeCode,
    TextEntityTypePre,
    TextEntityTypePreCode {
        language: Vec<u8>,
    },
    TextEntityTypeBlockQuote,
    TextEntityTypeExpandableBlockQuote,
    TextEntityTypeTextUrl {
        url: Vec<u8>,
    },
    TextEntityTypeMentionName {
        user_id: i64,
    },
    TextEntityTypeCustomEmoji {
        custom_emoji_id: i64,
    },
    TextEntityTypeMediaTimestamp {
        media_timestamp: i32,
    },
    TextEntityTypeDateTime {
        unix_time: i32,
        formatting_type: Option<DateTimeFormattingType>,
    },
}

// Ported from td/generate/scheme/td_api.tl, messageCopyOptions, without
// new_show_caption_above_media.
#[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
pub(crate) struct MessageCopyOptions {
    pub(crate) send_copy: bool,
    pub(crate) replace_caption: bool,
    pub(crate) new_caption: Option<FormattedText>,
}

// Ported from td/generate/scheme/td_api.tl, InputMessageContent, with
// inputMessageText, without the link preview options and clear_draft, and each
// captioned media with its caption alone.
#[expect(
    clippy::enum_variant_names,
    reason = "each variant keeps the name of its TL constructor"
)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum InputMessageContent {
    InputMessageText {
        text: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessageAnimation {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessageAudio {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessageDocument {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessagePaidMedia {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessagePhoto {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessageVideo {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessageVoiceNote {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessageWidget {
        caption: Option<FormattedText>,
    },
    #[cfg_attr(not(test), expect(dead_code, reason = "no check sends a caption yet"))]
    InputMessageSharedWidget {
        caption: Option<FormattedText>,
    },
}

// Ported from td/generate/scheme/td_api.tl, TextParseMode.
pub(crate) enum TextParseMode {
    TextParseModeMarkdown { version: i32 },
    TextParseModeHtml,
}

// Ported from td/generate/scheme/td_api.tl, parseTextEntities.
pub(crate) struct ParseTextEntities {
    pub(crate) text: Vec<u8>,
    pub(crate) parse_mode: Option<TextParseMode>,
}
