// Ported from telegram-bot-api/Query.h of telegram-bot-api at the commit in
// crate::pins::BOT_API_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

// Ported from telegram-bot-api/Query.h, Query, with its arguments alone.
pub(crate) struct Query<'a> {
    pub(crate) args: Vec<(&'a [u8], &'a [u8])>,
}

impl<'a> Query<'a> {
    // Ported from telegram-bot-api/Query.h, Query::has_arg().
    #[cfg_attr(not(test), expect(dead_code, reason = "no check copies a message yet"))]
    pub(crate) fn has_arg(&self, key: &[u8]) -> bool {
        let it = self.args.iter().find(|s| s.0 == key);
        it.is_some()
    }

    // Ported from telegram-bot-api/Query.h, Query::arg().
    pub(crate) fn arg(&self, key: &[u8]) -> &'a [u8] {
        let it = self.args.iter().find(|s| s.0 == key);
        it.map_or(&[], |it| it.1)
    }
}

// Ported from telegram-bot-api/Query.h, JsonQueryError, without its
// parameters.
pub(crate) struct JsonQueryError {
    pub(crate) error_code: i32,
    pub(crate) description: Vec<u8>,
}

// Ported from telegram-bot-api/Query.h, fail_query(), without its query and
// its parameters.
pub(crate) fn fail_query(http_status_code: i32, description: &[u8]) -> JsonQueryError {
    JsonQueryError {
        error_code: http_status_code,
        description: description.to_vec(),
    }
}

#[cfg(test)]
mod tests;
