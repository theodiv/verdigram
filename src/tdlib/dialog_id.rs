// Ported from td/telegram/DialogId.h and td/telegram/DialogId.cpp of TDLib at
// the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::channel_id::{MAX_CHANNEL_ID, MAX_MONOFORUM_CHANNEL_ID};
use crate::tdlib::chat_id::MAX_CHAT_ID;
use crate::tdlib::user_id::UserId;

// Ported from td/telegram/DialogId.h, DialogType.
#[derive(Debug, PartialEq)]
enum DialogType {
    None,
    User,
    Chat,
    Channel,
    SecretChat,
}

// Ported from td/telegram/DialogId.h, DialogId.
#[derive(Clone, Copy)]
pub(crate) struct DialogId {
    id: i64,
}

impl DialogId {
    // Ported from td/telegram/DialogId.h, DialogId::ZERO_SECRET_CHAT_ID.
    const ZERO_SECRET_CHAT_ID: i64 = -2000000000000;

    // Ported from td/telegram/DialogId.h, DialogId::ZERO_CHANNEL_ID.
    const ZERO_CHANNEL_ID: i64 = -1000000000000;

    // Ported from td/telegram/DialogId.cpp, DialogId::is_valid().
    pub(crate) fn is_valid(&self) -> bool {
        self.get_type() != DialogType::None
    }

    // Ported from td/telegram/DialogId.cpp, DialogId::get_type().
    fn get_type(&self) -> DialogType {
        // Upstream's static_asserts hold the ranges below continuous.
        let id = self.id;
        if id < 0 {
            if MAX_CHAT_ID.wrapping_neg() <= id {
                return DialogType::Chat;
            }
            if Self::ZERO_CHANNEL_ID.wrapping_sub(MAX_CHANNEL_ID) <= id
                && id != Self::ZERO_CHANNEL_ID
            {
                return DialogType::Channel;
            }
            if Self::ZERO_SECRET_CHAT_ID.wrapping_add(i64::from(i32::MIN)) <= id
                && id != Self::ZERO_SECRET_CHAT_ID
            {
                return DialogType::SecretChat;
            }
            if Self::ZERO_CHANNEL_ID.wrapping_sub(MAX_MONOFORUM_CHANNEL_ID) <= id {
                return DialogType::Channel;
            }
        } else if 0 < id && id <= UserId::MAX_USER_ID {
            return DialogType::User;
        }
        DialogType::None
    }
}

// Ported from td/telegram/DialogId.cpp, DialogId::DialogId(UserId user_id).
impl From<UserId> for DialogId {
    fn from(user_id: UserId) -> Self {
        let id = if user_id.is_valid() { user_id.get() } else { 0 };
        Self { id }
    }
}

#[cfg(test)]
mod tests;
