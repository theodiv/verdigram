// Ported from td/telegram/UserId.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/telegram/UserId.h, UserId.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct UserId {
    id: i64,
}

impl UserId {
    // Ported from td/telegram/UserId.h, UserId::MAX_USER_ID.
    pub(crate) const MAX_USER_ID: i64 = (1 << 40) - 1;

    // Ported from td/telegram/UserId.h, UserId::UserId(int64 user_id).
    pub(crate) fn new(user_id: i64) -> Self {
        Self { id: user_id }
    }

    // Ported from td/telegram/UserId.h, UserId::is_valid().
    pub(crate) fn is_valid(&self) -> bool {
        0 < self.id && self.id <= Self::MAX_USER_ID
    }

    // Ported from td/telegram/UserId.h, UserId::get().
    pub(crate) fn get(&self) -> i64 {
        self.id
    }
}
