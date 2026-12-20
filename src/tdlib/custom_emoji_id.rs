// Ported from td/telegram/CustomEmojiId.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/telegram/CustomEmojiId.h, CustomEmojiId.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CustomEmojiId {
    id: i64,
}

impl CustomEmojiId {
    // Ported from td/telegram/CustomEmojiId.h,
    // CustomEmojiId::CustomEmojiId(int64 custom_emoji_id).
    pub(crate) fn new(custom_emoji_id: i64) -> Self {
        Self {
            id: custom_emoji_id,
        }
    }

    // Ported from td/telegram/CustomEmojiId.h, CustomEmojiId::is_valid().
    pub(crate) fn is_valid(&self) -> bool {
        self.id != 0
    }

    // Ported from td/telegram/CustomEmojiId.h, CustomEmojiId::get().
    pub(crate) fn get(&self) -> i64 {
        self.id
    }
}
