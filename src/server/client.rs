// Ported from telegram-bot-api/Client.cpp of telegram-bot-api at the commit in
// crate::pins::BOT_API_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::server::query::{JsonQueryError, Query, fail_query};
use crate::tdlib::td_api;
use crate::tdutils::status::{Result, Status};
use crate::tdutils::strings::{begins_with, is_digit, to_lower};

// Ported from telegram-bot-api/Client.cpp,
// Client::fail_query_with_error(PromisedQueryPtr query, int32 error_code,
//     td::CSlice error_message, td::CSlice default_message), as the error it
// answers with, without its rate limit and its rewrites of Telegram's error
// names.
pub(crate) fn fail_query_with_error<'a>(
    mut error_code: i32,
    mut error_message: &'a [u8],
    default_message: &'a [u8],
) -> JsonQueryError {
    if error_code < 400 || error_code == 404 {
        error_code = 400;
    } else if error_code == 403 {
        let mut is_server_error = true;
        for &c in error_message {
            if c == b'_' || c.is_ascii_uppercase() || is_digit(c) {
                continue;
            }

            is_server_error = false;
            break;
        }
        if is_server_error {
            error_code = 400;
        }
    }
    if error_code == 400 && !default_message.is_empty() {
        error_message = default_message;
    }
    let prefix: &[u8] = match error_code {
        400 => b"Bad Request",
        401 => b"Unauthorized",
        403 => b"Forbidden",
        500 => b"Internal Server Error",
        _ => {
            let mut description = b"Bad Request: ".to_vec();
            description.extend_from_slice(error_message);
            return fail_query(400, &description);
        }
    };

    if begins_with(error_message, prefix) {
        fail_query(error_code, error_message)
    } else {
        let mut error_str = prefix.to_vec();
        if let Some((&first, rest)) = error_message.split_first() {
            error_str.extend_from_slice(b": ");
            if rest
                .first()
                .is_some_and(|&c| c == b'_' || c.is_ascii_uppercase())
            {
                error_str.extend_from_slice(error_message);
            } else {
                error_str.push(to_lower(first));
                error_str.extend_from_slice(rest);
            }
        }
        fail_query(error_code, &error_str)
    }
}

// Ported from telegram-bot-api/Client.cpp, Client::JsonMessage, with its
// message's content alone.
pub(crate) struct JsonMessage<'a> {
    pub(crate) message: &'a td_api::Message,
}

impl<'a> JsonMessage<'a> {
    // Ported from telegram-bot-api/Client.cpp, Client::JsonMessage::store(),
    // the text of a text message, without its entities.
    pub(crate) fn store(&self) -> &'a [u8] {
        match &self.message.content {
            Some(td_api::MessageContent::MessageText { text: Some(text) }) => &text.text,
            // TDLib fills both in each message it sends, and upstream reads
            // them unchecked.
            None | Some(td_api::MessageContent::MessageText { text: None }) => &[],
        }
    }
}

// Ported from telegram-bot-api/Client.cpp, Client::get_formatted_text(),
// without its parse modes and its entities.
fn get_formatted_text(text: Vec<u8>) -> Result<td_api::FormattedText> {
    if text.len() > 1 << 15 {
        return Err(Status::error(400, "Text is too long"));
    }

    Ok(td_api::FormattedText {
        text,
        entities: Vec::new(),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::get_input_message_text(const Query *query), without its link
// preview options, its parse mode, and its entities.
fn get_input_message_text(query: &Query<'_>) -> Result<td_api::InputMessageContent> {
    get_input_message_text_from_text(query.arg(b"text").to_vec())
}

// Ported from telegram-bot-api/Client.cpp,
// Client::get_input_message_text(td::string text), without its link preview
// options, its parse mode, and its entities.
fn get_input_message_text_from_text(text: Vec<u8>) -> Result<td_api::InputMessageContent> {
    if text.is_empty() {
        return Err(Status::error(400, "Message text is empty"));
    }

    let formatted_text = get_formatted_text(text)?;

    Ok(td_api::InputMessageContent::InputMessageText {
        text: Some(formatted_text),
    })
}

// Ported from telegram-bot-api/Client.cpp,
// Client::process_send_message_query(), without its flood limit, up to its
// field.
pub(crate) fn process_send_message_query(query: &Query<'_>) -> Result<td_api::InputMessageContent> {
    get_input_message_text(query)
}

#[cfg(test)]
mod tests;
