// Ported from td/telegram/Td.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::documents_manager::DocumentsManager;
use crate::tdlib::option_manager::OptionManager;
use crate::tdlib::user_manager::UserManager;

// Ported from td/telegram/Td.h, Td, with the managers the paths read.
pub(crate) struct Td {
    pub(crate) documents_manager: DocumentsManager,
    pub(crate) option_manager: OptionManager,
    pub(crate) user_manager: UserManager,
}
