// Ported from tdutils/td/utils/Status.h of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from tdutils/td/utils/Status.h, Status, as the error it holds: an OK
// Status is Ok(()).
#[derive(Debug)]
pub(crate) struct Status {
    code: i32,
    message: String,
}

impl Status {
    // Ported from tdutils/td/utils/Status.h, Status::Error(int err, Slice message).
    pub(crate) fn error(err: i32, message: impl Into<String>) -> Self {
        Self {
            code: err,
            message: message.into(),
        }
    }

    // Ported from tdutils/td/utils/Status.h, Status::code().
    pub(crate) fn code(&self) -> i32 {
        self.code
    }

    // Ported from tdutils/td/utils/Status.h, Status::message().
    pub(crate) fn message(&self) -> &str {
        &self.message
    }
}

// Ported from tdutils/td/utils/Status.h, Result.
pub(crate) type Result<T> = std::result::Result<T, Status>;
