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
    message: Vec<u8>,
}

impl Status {
    // Ported from tdutils/td/utils/Status.h, Status::Error(int err, Slice message).
    pub(crate) fn error(err: i32, message: impl Into<Vec<u8>>) -> Self {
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
    pub(crate) fn message(&self) -> &[u8] {
        // Upstream reads the message as a C string, which ends at its first 0.
        self.message.split(|&c| c == 0).next().unwrap_or_default()
    }
}

// Ported from tdutils/td/utils/Status.h, Result.
pub(crate) type Result<T> = std::result::Result<T, Status>;
