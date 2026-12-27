// Ported from td/telegram/Document.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/telegram/Document.h, Document::Type, without Unknown,
// Sticker, and VideoNote.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum Type {
    Animation,
    Audio,
    General,
    Video,
    VoiceNote,
}

// Ported from td/telegram/Document.h, Document, with its type alone.
pub(crate) struct Document {
    pub(crate) r#type: Type,
}
