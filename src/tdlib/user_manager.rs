// Ported from td/telegram/UserManager.h and td/telegram/UserManager.cpp of
// TDLib at the commit in crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::tdlib::telegram_api::InputUser;
use crate::tdlib::user_id::UserId;
use crate::tdutils::status::{Result, Status};

// Ported from td/telegram/UserManager.h, UserManager, with the bot's own ID
// alone of its state: the users it knows come from Telegram's servers, which
// the port never reaches, so it knows none.
pub(crate) struct UserManager {
    pub(crate) my_id: UserId,
}

impl UserManager {
    // Ported from td/telegram/UserManager.cpp, UserManager::get_my_id().
    fn get_my_id(&self) -> UserId {
        self.my_id
    }

    // Ported from td/telegram/UserManager.cpp, UserManager::have_min_user(),
    // for a bot that knows no user.
    pub(crate) fn have_min_user(&self, _user_id: UserId) -> bool {
        false
    }

    // Ported from td/telegram/UserManager.cpp, UserManager::get_input_user(),
    // for a bot that knows no user.
    pub(crate) fn get_input_user(&self, user_id: UserId) -> Result<InputUser> {
        if user_id == self.get_my_id() {
            return Ok(InputUser::InputUserSelf);
        }

        if user_id.is_valid() {
            return Ok(InputUser::InputUser {
                user_id: user_id.get(),
                access_hash: 0,
            });
        }
        Err(Status::error(400, "User not found"))
    }

    // Ported from td/telegram/UserManager.cpp,
    // UserManager::get_input_user_force().
    pub(crate) fn get_input_user_force(&self, user_id: UserId) -> InputUser {
        let r_input_user = self.get_input_user(user_id);
        let Ok(input_user) = r_input_user else {
            // Upstream asserts CHECK(user_id.is_valid()) here.
            return InputUser::InputUser {
                user_id: user_id.get(),
                access_hash: 0,
            };
        };
        input_user
    }

    // Ported from td/telegram/UserManager.cpp,
    // UserManager::get_user_id_object(), without what it sends for a user it
    // knows nothing about.
    pub(crate) fn get_user_id_object(&self, user_id: UserId) -> i64 {
        user_id.get()
    }
}

#[cfg(test)]
mod tests;
