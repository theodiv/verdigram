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
