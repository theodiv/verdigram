// Ported from td/telegram/MessageContentDupType.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from td/telegram/MessageContentDupType.h, MessageContentDupType,
// without Send, SendViaBot, and SendQuickReply.
#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum MessageContentDupType {
    Forward,
    Copy,
    ServerCopy,
}
