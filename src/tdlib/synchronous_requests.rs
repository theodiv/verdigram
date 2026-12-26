// Ported from td/telegram/SynchronousRequests.h and
// td/telegram/SynchronousRequests.cpp of TDLib at the commit in
// crate::pins::TDLIB_COMMIT.
//
// Copyright Aliaksei Levin (levlam@telegram.org), Arseny Smirnov
// (arseny30@gmail.com) 2014-2026. Distributed under the Boost Software License,
// Version 1.0; see LICENSE-BOOST.

use crate::runtime::Recorder;
use crate::tdlib::message_entity::{
    get_text_entities_object, parse_html, parse_markdown, parse_markdown_v2,
};
use crate::tdlib::td_api::{self, TextParseMode};
use crate::tdutils::status::Status;
use crate::tdutils::utf8::{check_utf8, utf8_length};

// Ported from td/telegram/SynchronousRequests.h,
// SynchronousRequests::make_error().
fn make_error(code: i32, error: &[u8]) -> td_api::Error {
    td_api::Error {
        code,
        message: error.to_vec(),
    }
}

// Ported from td/telegram/SynchronousRequests.cpp,
// SynchronousRequests::do_request(td_api::parseTextEntities &request).
pub(crate) fn do_request(
    mut request: td_api::ParseTextEntities,
    recorder: &mut Recorder,
) -> Result<td_api::FormattedText, td_api::Error> {
    // Cleaning would drop each \r, which the parse may read as a separator, so
    // the text is only checked.
    if !check_utf8(&request.text) {
        return Err(make_error(400, b"Text must be encoded in UTF-8"));
    }
    let Some(parse_mode) = request.parse_mode else {
        return Err(make_error(400, b"Parse mode must be non-empty"));
    };

    let r_entities = 'parse: {
        if utf8_length(&request.text) > 65536 {
            break 'parse Err(Status::error(0, "Text is too long"));
        }
        match parse_mode {
            TextParseMode::TextParseModeHtml => parse_html(&mut request.text, recorder),
            TextParseMode::TextParseModeMarkdown { version } => {
                if version == 0 || version == 1 {
                    break 'parse parse_markdown(&mut request.text, recorder);
                }
                if version == 2 {
                    break 'parse parse_markdown_v2(&mut request.text, recorder);
                }
                Err(Status::error(0, "Wrong Markdown version specified"))
            }
        }
    };
    let entities = match r_entities {
        Ok(entities) => entities,
        Err(error) => {
            return Err(make_error(
                400,
                &[b"Can't parse entities: ".as_slice(), error.message()].concat(),
            ));
        }
    };

    Ok(td_api::FormattedText {
        text: request.text,
        entities: get_text_entities_object(None, &entities, false, -1),
    })
}

#[cfg(test)]
mod tests;
