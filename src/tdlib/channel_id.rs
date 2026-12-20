// Ported from td/telegram/ChannelId.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/telegram/ChannelId.h, ChannelId::MAX_CHANNEL_ID.
pub(crate) const MAX_CHANNEL_ID: i64 = 1000000000000 - (1 << 31);

// Ported from td/telegram/ChannelId.h, ChannelId::MAX_MONOFORUM_CHANNEL_ID.
pub(crate) const MAX_MONOFORUM_CHANNEL_ID: i64 = 3000000000000;
